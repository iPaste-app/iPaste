# 用 AI 部署 iPaste 同步服务

[协议](protocol-v1.md) · [OpenAPI](openapi.yaml) · [示例](examples/README.md) · [验证工具](conformance/README.md)

复制下面的任务给 AI。也可以直接附上 `docs/sync/` 目录。

```text
请在独立项目中为我实现并部署 iPaste 分类同步 v1 服务。
规范与工具：https://github.com/iPaste-app/iPaste/tree/main/docs/sync

1. 确认我的主机、域名、存储和预算，给出最简方案和费用。等我确认后部署。
2. 按 protocol-v1.md 和 openapi.yaml 实现 GET /api/v1/health 和 POST /api/v1/sync，
   用 examples/ 核对报文。配置 HTTPS、持久化存储、密钥轮换和加密备份。
3. 新建空白测试空间，按 conformance/README.md 运行读写验证，再检查重启持久性、
   空间隔离和备份恢复。密钥由我在本机注入，验证时使用 IPASTE_API_KEY。
4. 交付源码、配置模板、部署和回滚命令、验证结果，以及正式服务的基址和接入步骤。
```

## English

Copy this brief into your AI assistant. You can also attach the `docs/sync/` directory.

```text
Build and deploy a private iPaste category sync v1 service in a separate project.
Contract and tools: https://github.com/iPaste-app/iPaste/tree/main/docs/sync

1. Ask about my host, domain, storage, and budget. Propose a minimal setup and cost.
   Wait for my approval before deployment.
2. Implement GET /api/v1/health and POST /api/v1/sync using protocol-v1.md,
   openapi.yaml, and examples/. Configure HTTPS, durable storage, key rotation,
   and encrypted backups.
3. Follow conformance/README.md to run the write check in a fresh, dedicated empty
   workspace. Check restart persistence, workspace isolation, and backup recovery.
   I’ll supply keys locally, using IPASTE_API_KEY for the verifier.
4. Deliver source, configuration templates, deployment and rollback commands,
   test results, the production base URL, and steps to connect iPaste.
```
