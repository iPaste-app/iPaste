# iPaste 分类同步协议 v1

[接入指南](README.zh-CN.md) · [OpenAPI](openapi.yaml) · [完整报文](examples/README.md) · [验证工具](conformance/README.md)

客户端提交本地操作，服务端按工作空间串行写入，返回每个操作的结果和一页变更。[OpenAPI](openapi.yaml) 定义字段和类型，本文约定事务、冲突与重放规则。

## 连接与鉴权

- **基址**：客户端去掉末尾的 `/`，再追加接口路径。`https://sync.example.com/team` 对应 `/team/api/v1/health` 和 `/team/api/v1/sync`。基址由协议、主机、可选端口和路径组成，空格编码为 `%20`。
- **传输**：HTTPS，UTF-8 `application/json`。HTTP 限 `localhost`、`127.0.0.1`、`[::1]` 三个字面主机。接口直接响应，关闭重定向、缓存和敏感日志。
- **鉴权**：两个接口均使用 `Authorization: Bearer <API_KEY>`。密钥由一个或多个可见 ASCII 字符（`0x21`–`0x7E`）组成。服务端先验证密钥，再用授权空间校验请求中的 `workspaceId`。
- **空间**：`workspaceId` 在同一基址下永久唯一，独立于密钥。轮换密钥时保留空间 ID、版本和操作结果。客户端按基址和空间 ID 隔离游标、版本与待提交操作。`deviceId` 仅标识设备。

## GET /api/v1/health

鉴权通过且空间可读写时返回 `200`。除 `workspaceId` 外，其余值固定。客户端限时 8 秒，响应上限 64 KiB。

```json
{
  "ok": true,
  "service": "ipaste-cloud",
  "protocolVersion": 1,
  "workspaceId": "ws-notes",
  "capabilities": { "incrementalSync": true }
}
```

## POST /api/v1/sync

先处理本批操作，再读取变更。`changes: []` 表示纯拉取。测试连接时，客户端以此方式读取第一页；用户确认合并后开始写入。

```json
{ "workspaceId": "ws-notes", "deviceId": "device-a", "cursor": 0, "changes": [] }
```

空空间返回 `200`：

```json
{ "ok": true, "workspaceId": "ws-notes", "cursor": 0, "acknowledged": [], "conflicts": [], "changes": [], "hasMore": false }
```

| 字段 | 约定 |
| --- | --- |
| 请求 `changes[]` | 最多 100 个 `{operationId, entity, action, id, baseRevision, data?}`。批内操作 ID 唯一，先建分类再建条目。 |
| `acknowledged[]` | 成功操作的 `{operationId, revision}`，版本对应本次写入的事件。 |
| `conflicts[]` | 冲突操作的 `{operationId, current}`，`current` 是完整的服务端变更。 |
| 响应 `changes[]` | 最多 200 个 `{revision, entity, action, id, data?}`，含本设备的写入。 |
| `cursor`、`hasMore` | 本页结束位置、是否有下一页。 |

响应回传请求的 `workspaceId`。每个提交的 `operationId` 在 `acknowledged` 和 `conflicts` 中合计出现一次。空数组写作 `[]`。客户端限时 30 秒，响应上限 16 MiB；按完整事件分页。

## 实体与版本

`id` 标识实体，`operationId` 标识一次编辑，均由客户端生成。所有 ID 为非空白字符串。实体 ID、`categoryId` 和 `clipSnapshotId` 最长 256 个 UTF-8 字节，排除控制字符。

`upsert` 携带完整 `data`，`delete` 省略 `data` 键。请求、变更和 `current` 共用以下字段：

| `entity` | `data` 必填字段 |
| --- | --- |
| 两者共有 | `sortOrder`、`createdAt`、`updatedAt` |
| `category` 另含 | `name`、`color` |
| `categoryItem` 另含 | `categoryId`、`clipSnapshotId`、`clipType`、`contentHash`、`displayName`、`previewText`、`text`、`isPinned`、`pinOrder` |

- `clipType` 取 `text`、`link`、`color`、`html`。`name` 和 `contentHash` 为非空白字符串。原样保存并返回 `clipSnapshotId` 和 `contentHash`，按客户端提交的哈希值判重。
- `isPinned` 为布尔值。`sortOrder` 和 `pinOrder` 为有符号 JSON 安全整数。`displayName` 和 `pinOrder` 可为 `null`。其余字段为字符串。时间为 UTC RFC 3339，精确到毫秒，如 `2026-01-01T08:00:00.000Z`，也接受 `+00:00` 偏移量。
- `revision` 是空间内跨实体严格递增的正整数，每个事件独占一个版本。`baseRevision` 是编辑前的实体版本，新建用 `0`。`cursor` 是已读位置，初始为 `0`。三者上限均为 `9007199254740991`。

## 提交与冲突

同一空间内串行执行。校验空间、游标和整批格式后，在一个事务中按请求顺序处理。实体、版本、日志、删除记录和操作结果一起提交。校验或存储失败时整批回滚；业务冲突只影响对应操作，随 `200` 响应返回。

1. **幂等**：按 `(workspaceId, operationId)` 查重。比较完整操作对象，忽略 JSON 键顺序。内容相同则复用首次确认或冲突结果，按本次游标取页；内容不同则拒绝整批。新编辑使用新操作 ID。
2. **删除**：即使基础版本过旧也接受删除。为该 ID 写入永久删除事件（墓碑）。删除分类时，在同一事务中为每个存活子项分别写入墓碑，级联事件只进入变更流。恢复内容使用新 ID。
3. **写入**：新建使用基础版本 `0`，更新要求基础版本等于实体当前版本。成功后分配新版本、记录完整变更并确认。冲突时保留现有版本，按下表返回 `current`。

| 冲突 | `current` |
| --- | --- |
| 条目所属分类已删除 | 父分类墓碑 |
| 目标 ID 已删除 | 目标墓碑 |
| 实体版本不匹配 | 目标当前变更 |
| 同一分类中另一条目具有相同 `contentHash` | 已有条目的 ID、版本和完整数据 |

客户端按 `current` 的实体和 ID 合并，保留冲突的本机副本。并发更新以实体版本裁决。

## 分页与恢复

- 从 `revision > cursor` 的第一条事件起，按版本升序连续取一页。响应游标等于本页末条事件的版本。空页沿用请求游标，`hasMore: false`。有后续页时，以新游标和 `changes: []` 继续拉取。
- **游标只跟随 `changes`。** 例如[首次写入](examples/01-create.response.json)确认版本 1、2，第一页返回版本 1，游标为 1；[下一页](examples/02-pull.response.json)返回版本 2，游标才推进至 2。
- 客户端校验整页后，将操作结果、数据和游标一起落盘。超时或响应无效时，保留游标和待提交操作，以原 ID、原内容重试。
- `cursor: 0` 始终支持按原顺序和版本重放全部事件，含级联墓碑。非零游标过期时，服务端在写入前返回 `409 CURSOR_EXPIRED`。客户端从 `0` 拉完所有页，再继续提交待同步操作。

## 错误响应

```json
{ "ok": false, "error": { "code": "WORKSPACE_MISMATCH", "message": "Workspace does not match the API key." } }
```

| HTTP | 处理 |
| --- | --- |
| 400 / 422 | 修正参数、批次大小或操作 ID 复用错误。 |
| 401 / 403 | 检查密钥和权限。 |
| 409 `WORKSPACE_MISMATCH` | 服务端在读写业务数据前拒绝请求；客户端暂停同步，重新测试并确认目标。 |
| 409 `CURSOR_EXPIRED` | 从 `0` 重放。 |
| 429 / 5xx | 保留队列，退避重试。 |
