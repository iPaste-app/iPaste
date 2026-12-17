# 验证同步服务

在 iPaste 仓库根目录使用 Node.js 22+ 运行。通过环境变量 `IPASTE_API_KEY` 提供密钥原文，`--url` 填服务基址。

## 只读检查

```sh
node docs/sync/conformance/verify.mjs --url https://sync.example.com/team
```

验证鉴权、空间匹配、响应格式和游标分页。脚本从 `0` 开始读取整个空间，每次提交空操作列表。

## 读写验证

**新建空白测试空间并配置独立密钥**，验证期间由脚本独占。脚本会创建和删除数据，留下变更日志、删除记录和操作结果。

```sh
node docs/sync/conformance/verify.mjs --url https://sync-test.example.com/team --allow-write
```

脚本确认空间为空后，创建一个分类和 100 个条目，模拟多设备编辑，检查幂等重试、事务回滚、冲突、级联删除和跨页重放。结束后撤销测试密钥，清除环境变量并销毁该空间。重跑时换用新空间。

退出码 `0` 表示所选检查通过。失败时按终端提示排查。重启持久性、跨空间隔离、密钥轮换和备份恢复需单独验证。

## 离线自检

```sh
node --test docs/sync/conformance/verify.test.mjs
```

此命令用本地报文测试验证器。校验 OpenAPI 和示例见[报文示例](../examples/README.md)。
