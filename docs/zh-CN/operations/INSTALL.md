# 安装、升级与卸载

发布包对应单节点部署形态：一个 API 进程、CLI 与 MCP 二进制、静态 Web 资源、政策内容与运维文档。

## 构建发布包

```bash
./tools/package/build.sh
```

输出为 `packages/digilegacy-<version>-linux-<arch>.tar.gz` 与同名 `.sha256` 文件。`web/node_modules` 不存在时会使用仓库里的 `web/package-lock.json` 安装依赖，然后走与验证门禁相同的 release 构建。

## 全新安装

```bash
tar -xzf packages/digilegacy-0.0.42-linux-x86_64.tar.gz -C /tmp
cd /tmp/digilegacy-0.0.42
./install.sh --prefix /opt/digilegacy --data-dir /var/lib/digilegacy
/opt/digilegacy/bin/digilegacy-start
```

`digilegacy-start` 会打印 Web 地址与本机登录链接（`http://127.0.0.1:8787/#token=…`），并在有桌面环境时自动用 `xdg-open` 打开；令牌只存在当前浏览器会话，打开后立即从地址栏移除。终端里的本机链接包含写令牌，不要转发。加 `--no-open` 可禁止自动打开浏览器。

安装脚本可重复执行用于升级：替换二进制、Web 资源、内容与文档，但保留 `etc/digilegacy.env` 和数据目录。写令牌只生成一次，且不打印。

`DIGILEGACY_ALLOW_PRIVATE_NETWORK` 与 `DIGILEGACY_OUTBOUND_ALLOWLIST` 不由安装脚本写入；部署使用 LAN 集成或明确出站主机表时，请手动加入环境文件。

## Web 控制台

默认情况下，API 服务会从同源直接托管构建好的 Web 控制台：安装布局下自动寻找 `<prefix>/web`，也支持 `DIGILEGACY_WEB_DIR` 指定目录。本机使用不需要 nginx，启动后打开 `http://127.0.0.1:8787/` 即可；未知的 `/api/*` 仍返回 JSON 404，未知的 `/family/*` 走原有 HTML 契约，前端 history 路由回退到 `index.html`，`/assets/*` 缺失返回 404 且带长期缓存。

公网 HTTPS 部署仍可使用同源 nginx 样例：`<prefix>/share/nginx/digilegacy.conf.example`（源码位置 `packaging/nginx/digilegacy.conf.example`），把 `root` 指向安装后的 `web/` 目录，并同时代理 `/api/` 与 `/family/`。简化示例如下：

```nginx
server {
  listen 443 ssl;
  server_name digilegacy.example.com;

  root /opt/digilegacy/web;
  index index.html;

  location / {
    try_files $uri $uri/ /index.html;
  }

  location /api/ {
    proxy_pass http://127.0.0.1:8787;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
  }

  location /family/ {
    proxy_pass http://127.0.0.1:8787;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
  }
}
```

由于 nginx 转发了 `Host $host`，必须把公网域名加入 `DIGILEGACY_ALLOWED_HOSTS`（或设置 `DIGILEGACY_PUBLIC_URL=https://digilegacy.example.com`）；服务会对未知 `Host` 返回 `403 FORBIDDEN`，用于阻止针对本机回环端口的 DNS 重绑定。本机用 `localhost` 或 IP 访问无需配置。

控制台按同源 `/api` 调用；除非明确补了 CORS，不要把 `VITE_API_BASE` 指向另一个源。示例已在 nginx 1.18.0 实测：`/`、`/settings`、`/api/v1/health` 与哈希资源均返回 200，安全/缓存头与样例一致；证据 `docs/operations/measurements/proxy-2026-11-20.json`。

> 安全提示：`#token=` 片段不会发往服务端，且前端读取后会从地址栏移除（`?token=` 查询串不再被接受，读取时会直接从地址栏清除且不保存）；但它仍会短暂出现在浏览器地址栏/历史与终端输出中。只在受信任的本机终端使用 `digilegacy-start` 打印的登录链接，不要放进聊天群、工单或截屏。若部署在无法信任本机其他用户的共享主机，请关闭自动打开并使用设置页手动粘贴令牌。

## 导出与检查点

```bash
set -a; . /opt/digilegacy/etc/digilegacy.env; set +a
/opt/digilegacy/bin/digilegacy-cli diagnostics export --allow-write --json
/opt/digilegacy/bin/digilegacy-cli security checkpoint --label pre-upgrade --json
/opt/digilegacy/bin/digilegacy-cli security verify <id> --json
```

`diagnostics export` 是脱敏结构快照，不是完整数据导出。迁移或灾难恢复应在停服后复制数据库与两个密钥文件，或按运行手册的离线检查点流程执行。

## 升级

1. 创建并验证检查点，记录 id。
2. 停服：`digilegacy-stop`。
3. 解压新发布包，用相同的 `--prefix` 与 `--data-dir` 运行 `install.sh`。
4. 启动后检查 `/api/v1/health`、`/api/v1/metrics` 与一条读路由。
5. 新版本失败时停服，按离线运行手册恢复旧二进制或检查点。

## 卸载

```bash
/opt/digilegacy/bin/digilegacy-uninstall
```

默认删除安装目录，但保留数据目录，并把 `db.key` / `config.key` 复制到 `<data>/keys/`。之后用同一 `--data-dir` 重装，安装脚本会先恢复这两个密钥，保留的数据库仍可读。`--purge-data` 会连数据目录一起删除，只应在已验证备份后使用。
