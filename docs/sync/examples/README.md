# v1 报文示例 / Wire examples

[协议](../protocol-v1.md) · [OpenAPI](../openapi.yaml) · [GET /api/v1/health](health.response.json)

下表是 `ws-notes` 中连续的 `POST /api/v1/sync` 请求和响应。设备 B、C 已读到版本 2。

These requests and responses trace one workspace, `ws-notes`. Devices B and C start at revision 2.

| 请求 / Request | 响应游标 / Cursor | 结果 / Result |
| --- | --- | --- |
| [A · create](01-create.request.json) | [0 → 1](01-create.response.json) | 确认两次写入，返回首条。Two writes acknowledged, one event returned. |
| [A · pull](02-pull.request.json) | [1 → 2](02-pull.response.json) | 拉取第二条。Fetch the second event. |
| [A · merge](03-merge.request.json) | [2 → 3](03-merge.response.json) | 改名成功，重复条目指向 `item-1`。Rename accepted; duplicate resolves to `item-1`. |
| [B · stale](04-stale.request.json) | [2 → 3](04-stale.response.json) | 版本冲突。Base 1 conflicts with revision 3. |
| [C · delete](05-delete.request.json) | [2 → 5](05-delete.response.json) | 删除优先，父子各记一条。Delete wins; parent and child get distinct tombstones. |
| [A · orphan](06-orphan.request.json) | [3 → 5](06-orphan.response.json) | 两次冲突均返回父分类墓碑。Both conflicts return the parent tombstone. |
| [D · replay](07-replay.request.json) | [0 → 5](07-replay.response.json) | 重放全部五条事件。Replay all five events. |

HTTP 409：[游标过期 / Expired cursor](cursor-expired.response.json) · [空间不符 / Workspace mismatch](workspace-mismatch.response.json)

## 离线校验 / Offline validation

在仓库根目录的 Python 虚拟环境中校验 OpenAPI、报文、游标和重放结果。

Run from the repository root in a Python virtual environment to validate the schema, messages, cursors, and replay.

```sh
python -m pip install "openapi-spec-validator>=0.7,<1" "jsonschema[format]>=4.18,<5" "PyYAML>=6,<7"
python docs/sync/examples/validate.py
```
