import { blobBase64 } from "./schema";
import { docApi } from "./api";
import { d } from "./labels";
export async function importImages(files: File[]) {
  const images = [];
  for (const file of files) {
    if (
      file.size > 12 * 1024 * 1024 ||
      !/^image\/(png|jpeg|gif|webp)$/.test(file.type)
    )
      throw Error(d("imageError"));
    images.push({
      type: "image",
      attrs: { src: await docApi.addImage(await blobBase64(file)), alt: "" },
    });
  }
  return images;
}
