#import <AVFoundation/AVFoundation.h>
#import <Accelerate/Accelerate.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <Foundation/Foundation.h>
#import <VideoToolbox/VideoToolbox.h>
#import <dispatch/dispatch.h>

static const CMTimeScale MP4TimeScale = 1000000;

static NSString *WriterError(NSString *operation, NSError *error) {
    if (!error) return operation;
    NSError *cause = error.userInfo[NSUnderlyingErrorKey] ?: error;
    return [NSString stringWithFormat:@"%@: %@ (%@ %ld)", operation,
            error.localizedDescription, cause.domain, (long)cause.code];
}

static NSString *VideoError(NSString *operation, long status) {
    return [NSString stringWithFormat:@"%@ (%ld)", operation, status];
}

static NSDictionary *VideoSettings(uint32_t width, uint32_t height, uint32_t fps, uint32_t bitrate) {
    return @{
        AVVideoCodecKey: AVVideoCodecTypeH264,
        AVVideoWidthKey: @(width),
        AVVideoHeightKey: @(height),
        // Enable rather than require hardware, leaving the software fallback to VT.
        AVVideoEncoderSpecificationKey: @{
            (__bridge NSString *)kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder: @YES,
        },
        AVVideoCompressionPropertiesKey: @{
            AVVideoAverageBitRateKey: @(bitrate),
            AVVideoExpectedSourceFrameRateKey: @(fps),
            AVVideoAllowFrameReorderingKey: @NO,
            AVVideoMaxKeyFrameIntervalDurationKey: @2,
        },
        AVVideoColorPropertiesKey: @{
            AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
            AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
            AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
        },
    };
}

static NSString *CopyPixels(CVPixelBufferRef buffer, const uint8_t *rgba,
                            uint32_t width, uint32_t height) {
    if (CVPixelBufferGetWidth(buffer) != width || CVPixelBufferGetHeight(buffer) != height) {
        return @"MP4 frame dimensions changed";
    }
    CVReturn status = CVPixelBufferLockBaseAddress(buffer, 0);
    if (status != kCVReturnSuccess) return VideoError(@"Cannot lock video buffer", status);

    // Both buffers are top-down. Preserve Core Video's row padding and replace
    // alpha with opaque while swapping R and B in a single vectorized pass.
    vImage_Buffer source = {(void *)rgba, height, width, (size_t)width * 4};
    vImage_Buffer target = {CVPixelBufferGetBaseAddress(buffer), height, width,
                            CVPixelBufferGetBytesPerRow(buffer)};
    const uint8_t channels[4] = {2, 1, 0, 3};
    const Pixel_8888 opaque = {0, 0, 0, 255};
    vImage_Error result = kvImageInvalidParameter;
    if (target.data && target.rowBytes >= source.rowBytes) {
        result = vImagePermuteChannelsWithMaskedInsert_ARGB8888(
            &source, &target, channels, 0x1, opaque, kvImageNoFlags);
    }
    status = CVPixelBufferUnlockBaseAddress(buffer, 0);
    if (result != kvImageNoError) return VideoError(@"Cannot convert RGBA to BGRA", result);
    if (status != kCVReturnSuccess) return VideoError(@"Cannot unlock video buffer", status);

    // Describe the RGB source separately from the Rec. 709 Y'CbCr output.
    CVBufferSetAttachment(buffer, kCVImageBufferColorPrimariesKey,
                          kCVImageBufferColorPrimaries_ITU_R_709_2, kCVAttachmentMode_ShouldPropagate);
    CVBufferSetAttachment(buffer, kCVImageBufferTransferFunctionKey,
                          kCVImageBufferTransferFunction_sRGB, kCVAttachmentMode_ShouldPropagate);
    return nil;
}

@interface IPasteMP4Encoder : NSObject
@end

@implementation IPasteMP4Encoder {
    AVAssetWriter *_writer;
    AVAssetWriterInput *_input;
    CVPixelBufferPoolRef _pool;
    CMVideoFormatDescriptionRef _format;
    CMTime _endTime;
}

- (NSString *)open:(const char *)path width:(uint32_t)width height:(uint32_t)height
                fps:(uint32_t)fps bitrate:(uint32_t)bitrate {
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
    NSError *error = nil;
    _writer = [[AVAssetWriter alloc] initWithURL:url fileType:AVFileTypeMPEG4 error:&error];
    if (!_writer) return WriterError(@"Cannot create MP4 writer", error);

    NSDictionary *settings = VideoSettings(width, height, fps, bitrate);
    if (![_writer canApplyOutputSettings:settings forMediaType:AVMediaTypeVideo]) {
        return @"Unsupported H.264 video settings";
    }
    _input = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:settings];
    _input.expectsMediaDataInRealTime = YES;
    _input.mediaTimeScale = MP4TimeScale;
    _writer.movieTimeScale = MP4TimeScale;
    if (![_writer canAddInput:_input]) return @"Cannot add H.264 track to MP4";
    [_writer addInput:_input];

    NSDictionary *attributes = @{
        (__bridge NSString *)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_32BGRA),
        (__bridge NSString *)kCVPixelBufferWidthKey: @(width),
        (__bridge NSString *)kCVPixelBufferHeightKey: @(height),
        (__bridge NSString *)kCVPixelBufferIOSurfacePropertiesKey: @{},
    };
    CVReturn status = CVPixelBufferPoolCreate(NULL, NULL, (__bridge CFDictionaryRef)attributes, &_pool);
    if (status != kCVReturnSuccess) return VideoError(@"Cannot create video buffer pool", status);
    if (![_writer startWriting]) return WriterError(@"Cannot start MP4 writer", _writer.error);
    [_writer startSessionAtSourceTime:kCMTimeZero];
    if (_writer.status != AVAssetWriterStatusWriting) {
        return WriterError(@"Cannot start MP4 session", _writer.error);
    }
    return nil;
}

- (NSString *)push:(const uint8_t *)rgba width:(uint32_t)width height:(uint32_t)height
              start:(int64_t)start end:(int64_t)end {
    // Apply backpressure on the dedicated worker, not the UI. Do not silently
    // lose a sample or wait indefinitely on a stalled codec.
    NSProcessInfo *clock = NSProcessInfo.processInfo;
    NSTimeInterval deadline = clock.systemUptime + 5.0;
    while (_writer.status == AVAssetWriterStatusWriting && !_input.readyForMoreMediaData) {
        if (clock.systemUptime >= deadline) return @"Timed out waiting for the H.264 encoder";
        [NSThread sleepForTimeInterval:0.002];
    }
    if (_writer.status != AVAssetWriterStatusWriting) {
        return WriterError(@"MP4 writer stopped", _writer.error);
    }

    CVPixelBufferRef pixels = NULL;
    CVReturn status = CVPixelBufferPoolCreatePixelBuffer(NULL, _pool, &pixels);
    if (status != kCVReturnSuccess) return VideoError(@"Cannot allocate video buffer", status);
    CMSampleBufferRef sample = NULL;
    @try {
        NSString *error = CopyPixels(pixels, rgba, width, height);
        if (error) return error;
        if (!_format) {
            OSStatus result = CMVideoFormatDescriptionCreateForImageBuffer(NULL, pixels, &_format);
            if (result != noErr) return VideoError(@"Cannot describe video buffer", result);
        }
        // Unlike a pixel-buffer adaptor this supplies a duration even when the
        // entire movie is one frame. The fps setting is only an encoder hint.
        CMSampleTimingInfo timing = {
            .duration = CMTimeMake(end - start, MP4TimeScale),
            .presentationTimeStamp = CMTimeMake(start, MP4TimeScale),
            .decodeTimeStamp = kCMTimeInvalid,
        };
        OSStatus result = CMSampleBufferCreateReadyWithImageBuffer(
            NULL, pixels, _format, &timing, &sample);
        if (result != noErr) return VideoError(@"Cannot create MP4 sample", result);
        if (![_input appendSampleBuffer:sample]) {
            return WriterError(@"Cannot append H.264 frame", _writer.error);
        }
        _endTime = CMTimeMake(end, MP4TimeScale);
        return nil;
    } @finally {
        if (sample) CFRelease(sample);
        CVPixelBufferRelease(pixels);
    }
}

- (NSString *)finish {
    if (!CMTIME_IS_VALID(_endTime)) return @"Cannot finish an empty MP4";
    if (_writer.status != AVAssetWriterStatusWriting) {
        return WriterError(@"MP4 writer stopped", _writer.error);
    }
    [_writer endSessionAtSourceTime:_endTime];
    [_input markAsFinished];

    // ARC keeps the semaphore alive even if completion arrives after timeout.
    // The completion handler never borrows the encoder or any Rust storage.
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    [_writer finishWritingWithCompletionHandler:^{ dispatch_semaphore_signal(done); }];
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 30 * NSEC_PER_SEC))) {
        return @"Timed out finalizing MP4";
    }
    if (_writer.status != AVAssetWriterStatusCompleted) {
        return WriterError(@"Cannot finalize MP4", _writer.error);
    }
    return nil;
}

- (void)dealloc {
    // Rust may release its last reference without calling finish, including
    // when the recording channel closes or an earlier operation failed.
    @autoreleasepool {
        @try {
            if (_writer.status == AVAssetWriterStatusWriting) [_writer cancelWriting];
        } @catch (...) {
            // Cancellation is best effort; never unwind through Rust's Drop.
        }
        _input = nil;
        _writer = nil;
        if (_format) CFRelease(_format);
        if (_pool) CVPixelBufferPoolRelease(_pool);
    }
}
@end

// Rust provides an autorelease pool per call. Keep exceptions on this side of
// the ABI, including invalid-setting exceptions that precede any NSError.
static NSString *Guard(NSString *(^operation)(void)) {
    @try {
        return operation();
    } @catch (NSException *exception) {
        return [NSString stringWithFormat:@"AVFoundation %@: %@", exception.name, exception.reason];
    } @catch (...) {
        return @"Unexpected exception in AVFoundation";
    }
}

NSString *ipaste_mp4_open(const char *path, uint32_t width, uint32_t height,
                          uint32_t fps, uint32_t bitrate, void **out) {
    return Guard(^NSString *(void) {
        IPasteMP4Encoder *encoder = [IPasteMP4Encoder new];
        NSString *error = [encoder open:path width:width height:height fps:fps bitrate:bitrate];
        if (!error) *out = (__bridge_retained void *)encoder;
        return error;
    });
}

NSString *ipaste_mp4_push(IPasteMP4Encoder *encoder, const uint8_t *rgba,
                          uint32_t width, uint32_t height, int64_t start, int64_t end) {
    return Guard(^NSString *(void) {
        return [encoder push:rgba width:width height:height start:start end:end];
    });
}

NSString *ipaste_mp4_finish(IPasteMP4Encoder *encoder) {
    return Guard(^NSString *(void) { return [encoder finish]; });
}
