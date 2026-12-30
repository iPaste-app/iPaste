# Self-hosted category sync

[中文](README.zh-CN.md) · [Deploy with AI](AI-DEPLOY.md#english) · [Protocol v1](protocol-v1.md) · [OpenAPI](openapi.yaml) · [Examples](examples/README.md)

iPaste syncs categories and their saved text, links, colors, and HTML across devices, including names, order, and pins. Sync is off by default.

## Connect your devices

You’ll need a base URL and an API key. Starting from scratch? [Set up a service](#set-up-a-service) first.

1. Open **Settings → Cloud Sync** and select **Enable sync**.
2. Enter the base URL (for example, `https://sync.example.com/team`) and the raw API key. Select **Test connection**. This reads the service status and the first page of changes.
3. Check the workspace and local record count, tick the confirmation box, and select **Connect and merge**. Once the first sync finishes, connect your other devices to the same workspace.

Edits and deletions sync both ways. Switching workspaces merges local categories and their contents into the new workspace. Check **Kept locally** for copies of conflicting edits.

- **Turn off sync** to pause after confirmation. Your connection and both copies stay in place. Edits and deletions sync when you turn it back on.
- **Remove connection** while sync is off to clear the saved address and key on this device. Data stays on this device and in the cloud.
- **Rotate the key** via **Edit**. Enter the new key, test, and save. iPaste stores keys in the system keyring. Leave the field blank to reuse the key for the same URL.

## Set up a service

Give the [deployment brief](AI-DEPLOY.md#english) to an AI assistant or implement two endpoints using the [protocol](protocol-v1.md):

| Endpoint | Purpose |
| --- | --- |
| `GET /api/v1/health` | Check the key, workspace, and storage readiness |
| `POST /api/v1/sync` | Submit edits and return the results plus one page of changes |

Use HTTPS and a durable transactional database. HTTPS encrypts traffic; the server can read synced content. Each key grants read and write access to a whole workspace.

Run the [write check](conformance/README.md) in a fresh, dedicated empty workspace. Create a separate production workspace, encrypt backups, and test restores regularly.
