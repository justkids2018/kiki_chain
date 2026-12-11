# Kiki Chain 部署总览

> 本文以当前仓库中的 `scripts/deploy-release/`、`.github/workflows/docker-release.yml` 和 `kiki_server/database/` 为准。文档只说明配置位置和流程，不记录生产密码、JWT 密钥、七牛密钥或 SSH 私钥。

## 1. 一句话架构

项目部署在腾讯云 Ubuntu 服务器上，使用 GitHub Actions 构建 Docker 镜像并推送到 GHCR，服务器通过 Docker Compose 运行 PostgreSQL、Rust 后端和管理后台，宿主机 Nginx 负责 HTTPS、域名入口和反向代理。

```text
用户/客户端
    ↓ HTTPS
腾讯云宿主机 Nginx（80/443、TLS）
    ├─ /api/  → Backend 容器
    ├─ /cdn/  → 七牛 CDN
    └─ /     → Admin 容器

Backend 容器 → PostgreSQL 容器（Docker 网络）
```

## 2. 使用的主要组件

| 组件 | 用途 | 当前配置事实源 |
|---|---|---|
| Docker | 封装后端、管理后台和数据库运行环境 | `scripts/deploy-release/docker-compose.yml` |
| Docker Compose | 在单台腾讯云服务器编排三个容器 | 同上 |
| GitHub Actions | 构建镜像、推送 GHCR、通过 SSH 触发部署 | `.github/workflows/docker-release.yml` |
| GHCR | 保存后端和管理后台镜像 | Workflow 中的 `ghcr.io/justkids2018/...` |
| Nginx | 公网入口、HTTPS、反向代理、CDN 代理 | `scripts/deploy-release/nginx/site.conf.template` |
| PostgreSQL 15 | 业务数据库 | `scripts/deploy-release/docker-compose.yml` |
| Rust 后端 | API 和业务服务 | `kiki_server/Dockerfile` |
| Admin 前端 | 管理后台网页 | `kiki_admin/Dockerfile` |
| 七牛云 | 图片、音频等对象资源存储/CDN | `kiki_server/.env` 与部署 profile |

## 3. Docker 服务

当前 Compose 有三个服务：

### PostgreSQL

- 镜像：`postgres:15`
- 容器内端口：`5432`
- 数据卷：`kiki_unified_pgdata`
- 初始化脚本：`kiki_server/database/init.sql`
- 健康检查：`pg_isready`
- 数据库名、用户和密码由部署环境变量注入

### Backend

- 镜像：`ghcr.io/justkids2018/kiki-chain-backend:<tag>`
- 容器内端口：`8001`
- 通过 Docker 网络使用数据库服务名 `postgres` 连接 PostgreSQL
- 使用的运行时配置包括数据库地址、JWT 密钥、日志级别、七牛配置和 Apple 应用标识
- 健康检查：访问容器内 `8001` 端口；部署后额外检查 `/health`

### Admin

- 镜像：`ghcr.io/justkids2018/kiki-chain-admin:<tag>`
- 容器内端口：`80`
- 构建时和运行时注入 API 基础地址

## 4. 腾讯云当前端口和域名

腾讯 profile 位于 `scripts/deploy-release/profiles/tencent.env`。当前生产 profile 使用：

| 项目 | 当前值/规则 |
|---|---|
| 服务器 | 腾讯云 CVM，地址由 `DEPLOY_SERVER_IP` 提供 |
| SSH 用户 | 默认 `ubuntu` |
| 远端目录 | 默认 `~/kiki_chain` |
| 主域名/API | `kiki.keepthinking.me` |
| 管理后台域名 | `admin.keepthinking.me` |
| Admin 宿主机端口 | `18180`，仅供本机 Nginx 访问 |
| Backend 宿主机端口 | `18101`，仅供本机 Nginx 访问 |
| PostgreSQL 宿主机端口 | `15433`；当前 profile 的绑定地址需要特别注意公网暴露风险 |
| TLS 证书域名 | `keepthinking.me` |

> 旧架构文档中仍能看到 `18080/18001/15432` 等旧端口；实际部署应以当前 `tencent.env` 生成的 `deploy.env` 和 `deploy-manifest.txt` 为准。

## 5. Nginx 配置方式

部署脚本会生成并安装宿主机配置：

```text
/etc/nginx/conf.d/kiki-unified.conf
```

主要规则：

- HTTP 统一跳转 HTTPS
- `https://kiki.keepthinking.me/api/` 反向代理到 Backend
- `https://kiki.keepthinking.me/` 反向代理到 Admin
- `https://admin.keepthinking.me/api/` 反向代理到 Backend
- `/cdn/` 代理到七牛 CDN
- `/cdn-legacy/` 兼容旧图片域名
- 使用 Let's Encrypt 证书，证书路径由 `DEPLOY_TLS_CERT_DOMAIN` 决定

首次或修改 Nginx 入口时执行：

```text
./scripts/deploy-release/install-host-nginx.sh tencent
```

脚本会执行 `nginx -t`，通过后 reload Nginx。

## 6. 数据库如何配置和升级

数据库唯一事实源是：

```text
kiki_server/database/
├── init.sql
└── migrations/
```

### 首次部署

1. 启动 PostgreSQL 容器。
2. 创建数据库。
3. 创建 `schema_migrations` 记录表。
4. 基础表不存在时执行 `init.sql`。
5. 按版本号执行未应用的迁移文件。

### 后续部署

1. 启动并检查 PostgreSQL。
2. 先备份线上数据库到远端 `backups/`。
3. 根据 `schema_migrations` 只执行新增迁移。
4. 拉取新镜像并重新启动 Backend/Admin。

新增数据库结构只能添加到 `kiki_server/database/migrations/`，不能直接修改线上数据库，也不能通过删除 Docker volume 回滚。

## 7. 配置文件分别放在哪里

### 部署 profile

```text
scripts/deploy-release/profiles/tencent.env
```

负责服务器、域名、端口、镜像、数据库运行参数等部署差异。

### 后端本地运行配置

```text
kiki_server/.env
```

用于后端运行时默认配置，尤其是七牛相关配置。Step1 会读取它，并把需要的运行参数写入本地部署产物。

### 生成后的部署产物

```text
scripts/deploy-release/deploy_files/latest/deploy.env
scripts/deploy-release/deploy_files/latest/deploy-manifest.txt
```

这些文件用于本次发布，不应提交包含生产密钥的内容到公共仓库。

### GitHub Actions Secrets

Workflow 需要在 GitHub 仓库的 Settings → Secrets and variables → Actions 中配置：

- `TENCENT_SSH_PRIVATE_KEY`
- `DEPLOY_SERVER_IP`
- `DEPLOY_SSH_USER`
- `DEPLOY_REMOTE_DIR`
- 可选的宿主机端口覆盖项

SSH 私钥只放在 GitHub Secrets 或部署机器本地，腾讯云服务器和仓库只保存对应的公钥/授权结果。

## 8. 当前标准发布流程

### 自动发布

向 `main` 分支 push 后，GitHub Actions 会：

1. 构建 Backend Docker 镜像。
2. 构建 Admin Docker 镜像。
3. 推送两个镜像到 GHCR。
4. 通过 SSH 登录腾讯云。
5. 生成部署产物。
6. 备份数据库并执行增量迁移。
7. 拉取镜像并执行 `docker compose up -d`。
8. 检查容器状态和 Backend 健康接口。

### 手动发布

```text
./scripts/deploy-release/step1-prepare.sh tencent
./scripts/deploy-release/step2-deploy.sh tencent
./scripts/deploy-release/status.sh tencent
```

单独执行数据库发布：

```text
./scripts/deploy-release/db-release.sh tencent
```

## 9. 常用排查位置

| 问题 | 先看哪里 |
|---|---|
| 镜像是否构建成功 | GitHub Actions 的 `Docker Build and Deploy` |
| 容器是否运行 | `status.sh` 或远端 `docker compose ps` |
| 后端接口是否正常 | `http://127.0.0.1:<Backend端口>/health` |
| 域名/HTTPS 问题 | `/etc/nginx/conf.d/kiki-unified.conf`、`nginx -t` |
| 数据库迁移问题 | 远端 `backups/`、`schema_migrations`、`db-release.sh` |
| 图片/音频不显示 | 七牛配置、Nginx 的 `/cdn/` 代理 |

## 10. 安全注意事项

- 不要把 SSH 私钥、数据库密码、JWT 密钥、七牛 Secret Key 写进 Git 或发到聊天中。
- 生产环境禁止执行 `docker compose down -v`，否则可能删除数据库卷。
- PostgreSQL 当前 profile 存在宿主机端口绑定配置，若需要公网访问，必须用腾讯云安全组和防火墙限制来源 IP；更安全的默认方案是只绑定 `127.0.0.1`，通过 SSH 隧道访问。
- 部署前保留数据库备份，迁移失败优先恢复备份或新增修复迁移。

## 11. 相关文档

- [部署体系与云厂商可移植性](../engineering/deployment-system.md)
- [部署架构文档](./DEPLOYMENT_ARCHITECTURE.md)
- [deploy-release 运行手册](./deploy-release-runbook.md)
- [数据库管理指南](./DATABASE_MANAGEMENT.md)
- [统一部署脚本说明](../../scripts/deploy-release/README.md)
