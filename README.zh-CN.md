<div align="center">

# <img src="images/brand/VRCX-0.png" alt="VRCX-0" width="25"> VRCX-0 Web

### 在浏览器里查看你的 VRChat 好友状态、好友记录与动态

简体中文 | [English](README.en.md)

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)
[![Upstream](https://img.shields.io/badge/upstream-Map1en%2FVRCX--0-4c566a?style=flat&labelColor=1f2328)](https://github.com/Map1en/VRCX-0)

Linux · macOS · Windows（任何能编译 Rust 的机器）

</div>

VRCX-0 Web 是 [VRCX-0](https://github.com/Map1en/VRCX-0) 的**自托管网页版**。它把 VRCX-0 的界面搬进浏览器：好友在线状态、好友位置、好友记录、动态（Feed）、通知、收藏、群组、活动时间线、图表等，都可以在手机或电脑上打开网页查看；不需要游戏客户端的写操作（拉黑/静音、邀请、好友请求、资料、收藏、群组管理等）也可以在网页里完成。

服务器自己登录 VRChat 并保持实时连接，**不需要游戏客户端，也不需要游戏日志**。它适合放在一台常年开机的 Linux 小主机、NAS 或容器里。

> 这是第三方项目，不隶属 VRChat Inc.，也未获其认可或背书。VRChat 及所有相关标识均为 VRChat Inc. 的商标或注册商标。

## 能做什么

- 好友列表与在线/活跃/离线状态、好友位置、好友记录（Friend Log）
- 动态（Feed）与通知、浏览历史、活动时间线、图表与共同好友
- 收藏（好友/群组/世界/模型）、我的模型、搜索、群组、相册
- 不需要游戏客户端的写操作：拉黑/静音、发送或回应邀请、处理好友请求、修改资料、戳一戳（boop）、收藏增删与导入、群组管理、创建/关闭实例、模型与媒体上传
- 手机端自适应外壳：窄屏底部五栏导航、界面缩放、日/夜/跟随系统
- 11 种界面语言，与桌面版共用同一套前端代码

## 不包含什么

以下功能依赖桌面环境或 VRChat 游戏客户端，在 Web 版中被移除：

- 游戏日志、房间历史、玩家列表、聊天框（Chatbox）
- 截图/照片/Steam 截图等本地文件工具、崩溃转储、注册表备份、启动项
- VR 相关设置、媒体设置、桌面通知、任务栏/托盘图标、桌面小组件、TTS
- 开机自启、自动更新、Discord 集成、后台模式、窗口控制

## 写操作与安全（请先读这一段）

Web 宿主**会直接修改你的 VRChat 账号**。拉黑/静音、发送或回应邀请、处理好友请求、修改资料、戳一戳（boop）、收藏增删与导入、群组管理、创建/关闭实例、实例改名与日历关联、模型上传/删除、媒体与打印上传等命令都已实现，网页里点下去就会作用到你的账号上。

因此：**拿到访问令牌的浏览器会话等同于你的 VRChat 账号控制权**。请务必设置令牌；暴露到局域网或公网时自行加一层 HTTPS 反向代理，不要把无令牌的宿主（`VRCX0_WEB_NO_TOKEN=1`）放到不可信网络里。

它同时会写入自己的本地数据库（动态、通知、浏览历史、备忘录、本地设置）和你的登录凭据。「分享世界合集」不是写 VRChat，而是把你选中的世界列表发布到公共目录 `worlds.vrcx-0.dev` 并生成一个公开链接。

仍然不提供的：需要游戏客户端或桌面系统的功能（见上文「不包含什么」），以及其余未实现的命令——它们返回 `501` 并在日志里提示。状态自动化规则可以在网页里保存和开关，但规则只在桌面版后台生效，Web 版没有游戏运行状态，不会触发。

**请特别注意**：实时模块内建的「自动拒绝从未遇见过的人的好友请求」（设置 → 社交）。它默认关闭，但网页端仍然可以打开。由于 Web 版没有游戏日志，「是否遇见过」永远判定为否——**一旦打开，你会拒绝所有好友请求**。请保持关闭。

Web 宿主不采集遥测：遥测上报命令被直接丢弃，且宿主不链接任何遥测上报组件。

## 工作方式

- **前端零改动**：`src/` 与上游完全一致。`vite.web.config.mts` 把 `@tauri-apps/*` 指向 `web-shims/`（命令调用、事件订阅、图片地址、窗口与文件系统），并在构建时用正则去掉桌面/游戏相关界面。上游改动若让某条规则失配，**构建会直接报错**而不是静默失效。
- **后端是新写的宿主**：`crates/host-web`（二进制 `vrcx-0-web`），基于 axum + tokio，只依赖与桌面无关的上游 crate，不依赖 Tauri。
    - `GET /api/health`、`POST /api/command`、`GET /api/events`（WebSocket）、`GET /media/{protocol}/{*path}`，其余路径回退到前端单页应用。
    - 622 个前端命令中实现了 332 个；未实现的返回 `501` 并在日志里提示。写操作集中在 `crates/host-web/src/write_world_group.rs`、`write_social.rs`、`write_account.rs`。
- 数据目录默认是 `~/.config/VRCX-0`（Linux），可用 `--data-dir` 覆盖。同一数据目录同时只能有一个宿主实例（`runtime.lock`）。
- 本仓库是上游 VRCX-0 的 fork（`src/` 与上游一致），因此仓库里保留了上游的桌面版文档：`README.zh-Hant.md`、`README.ja-JP.md`、`README.ko-KR.md`、`README.fr-FR.md`，以及上游的 `LICENSE`。

## 快速开始

需要 Node.js ≥ 24.10、npm ≥ 11.5、Rust（开发时用的是 1.100.1）。

```bash
git clone https://github.com/IoriMaboroshi/VRCX-0-Web.git
cd VRCX-0-Web

npm ci
npm run build:web                              # 产出 dist-web/

cargo build --release -p vrcx-0-host-web
VRCX0_WEB_STATIC_DIR="$PWD/dist-web" \
VRCX0_WEB_TOKEN_FILE="$PWD/web-token" \
VRCX0_WEB_SECRETS_KEY="换成你自己的固定口令" \
  ./target/release/vrcx-0-web
```

第一次启动时 `web-token` 还不存在，宿主会生成一个随机令牌写进这个文件并在终端打印一次；之后每次启动都读这个文件。

建议把令牌放进文件（`VRCX0_WEB_TOKEN_FILE`）而不是 `VRCX0_WEB_TOKEN`：来自文件的令牌在设置页轮换时会写回该文件，重启后依然有效；通过 `VRCX0_WEB_TOKEN` 传入的令牌没有地方可存，重启就会变回原来的值。

开发时也可以用 `bash crates/host-web/run.sh`（跑 debug 版本，读取 `crates/host-web/.web-token` 与 `.web-secrets-key`），或 `npm run dev:web`（前端热更新，端口 9001，代理到 8790）。

打开 `http://127.0.0.1:8790`，粘贴访问令牌，然后在网页里登录 VRChat。登录状态保存在服务器上，之后打开网页无需再次登录。

## Docker

镜像：`ghcr.io/iorimaboroshi/vrcx-0-web`（`linux/amd64` 与 `linux/arm64`）。仓库根目录自带 [`compose.yaml`](compose.yaml)：

```bash
printf 'VRCX0_WEB_SECRETS_KEY=%s\n' "$(head -c 32 /dev/urandom | base64)" > .env
docker compose up -d
docker compose exec vrcx-0-web cat /data/web-token     # 首次启动自动生成的访问令牌
```

- 数据保存在命名卷 `vrcx-0-web-data` 里（挂载到容器内的 `/data`）。其中的 `web-token` 是访问令牌文件：首次启动由宿主自动生成，在设置页轮换时写回同一个文件，所以重启后依然有效。
- 用命名卷而不是 `./data` 绑定挂载：Docker 会以 root 创建绑定挂载的目录，而镜像以非 root 用户（uid `10001`）运行，宿主将无法写入。
- `VRCX0_WEB_SECRETS_KEY` 必须设置：它加密保存的 VRChat 登录，不设置时登录以明文写入数据卷。**保持不变**，换口令会让已保存的登录失效。
- 端口映射默认 `0.0.0.0:8790`；只想本机访问可设 `VRCX0_WEB_BIND=127.0.0.1`。版本用 `VRCX0_WEB_TAG` 指定，默认 `0.2.0`。
- 容器健康检查用宿主自带的 `--healthcheck`（探测 `/api/health`，无需令牌）。
- 自行构建：`docker build -t vrcx-0-web:0.2.0 .`（需要 BuildKit）。

## 自动发布

推送形如 `v<网页宿主版本>` 的标签（当前是 `v0.2.0`）会触发 [`.github/workflows/web-release.yml`](.github/workflows/web-release.yml)：构建前端与 `x86_64` / `aarch64` 宿主二进制、推送镜像到 ghcr，并创建 Release。Release 说明里会写明本次基于的上游 VRCX-0 版本（当前 `2.36.0`）。也可以在 Actions 里手动触发并填写标签。

## 配置

| 环境变量                    | 默认值                  | 说明                                                                   |
| --------------------------- | ----------------------- | ---------------------------------------------------------------------- |
| `VRCX0_WEB_PORT`            | `8790`                  | 监听端口                                                               |
| `VRCX0_WEB_ALLOW_LAN`       | 未设置                  | 设为 `1`/`true`/`yes`/`on` 时监听 `0.0.0.0`，否则只监听 `127.0.0.1`    |
| `VRCX0_WEB_STATIC_DIR`      | 未设置                  | 前端产物目录（`dist-web`）；不设置则只提供 API                         |
| `VRCX0_WEB_TOKEN`           | 自动生成                | 浏览器访问 API 所需的令牌                                              |
| `VRCX0_WEB_TOKEN_FILE`      | 未设置                  | 从文件读取令牌（优先于 `VRCX0_WEB_TOKEN`）；也是轮换后唯一能写回的地方 |
| `VRCX0_WEB_NO_TOKEN`        | 未设置                  | 设为 `1` 时不需要令牌（优先级最高），**只在可信网络里使用**            |
| `VRCX0_WEB_SECRETS_KEY`     | 机器派生                | 加密保存的 VRChat 登录所用的口令；换机器/容器时保持不变才能免重新登录  |
| `VRCX0_WEB_REALTIME_ORIGIN` | `http://localhost:9000` | 请求 VRChat 时使用的 Origin                                            |

如果三个令牌变量都没设置，宿主会生成一个随机令牌并在启动时打印一次。**建议自己固定一个令牌**，否则每次重启都要重新粘贴。

## 访问与鉴权

- 令牌可以通过 `Authorization: Bearer <token>`、`?token=<token>`、Cookie `vrcx0_web_token` 或 WebSocket 子协议传递（浏览器端使用 Cookie）。
- 首次打开网页会弹出令牌输入框；验证通过后保存在浏览器里。也可以在 **设置 → 系统 → 网页访问令牌** 里更换或清除，保存时会同步轮换服务器上的令牌。
- 轮换会写回 `VRCX0_WEB_TOKEN_FILE`，因此重启后依然有效。如果宿主是用 `VRCX0_WEB_TOKEN` 或自动生成的令牌启动的，就没有地方可存：轮换立即生效，但下次重启会恢复成原来配置的令牌，宿主也会打一条警告说明这一点。想让轮换长期生效，请用令牌文件启动宿主。
- `/api/health` 与前端静态文件不需要令牌；`/api/*` 与 `/media/*` 需要。
- `/media` 只允许 png/webp/jpg/jpeg，且路径必须位于数据目录内。
- **暴露到局域网或公网时请务必设置令牌**，并自行加一层 HTTPS 反向代理。

## 验证脚本

需要先停掉正在运行的宿主（数据目录有单实例锁）。

```bash
node crates/host-web/check-args.cjs      # 核对已实现命令与前端绑定的参数名
bash crates/host-web/smoke.sh            # API 冒烟（端口 8791）
bash crates/host-web/ws-smoke.sh         # WebSocket 首帧与鉴权（端口 8792）
bash crates/host-web/web-smoke.sh        # 静态资源 + 鉴权（端口 8793）
bash crates/host-web/auth-modes.sh       # 开放模式 / 令牌模式
bash crates/host-web/chrome-check.sh     # 确认桌面专属文案没有进包
bash crates/host-web/token-rotate-check.sh
```

## 维护与上游同步

- 前端与上游零差异，合并上游时不会冲突；需要人工同步的只有 `vite.web.config.mts` 里被改写的 21 个文件（路由、导航、设置页、状态栏等）。
- 上游新增的命令在 Web 版会直接返回 `501`，需要补实现。`node crates/host-web/check-args.cjs --list-unserved` 会列出全部未实现的命令。
- 桌面专属功能的增删需要在 `vite.web.config.mts` 里同步调整规则。

## 已知限制

- 不是完整版 VRCX-0：凡是需要游戏客户端或桌面系统的功能都没有（见上文「不包含什么」）。
- 实时连接断开重连后，前端会收到一次全量好友投影；极少数情况下可能需要手动刷新页面。
- 首次部署需要手动登录一次 VRChat；账号被登出后需要重新登录。

## 许可

本项目基于 [VRCX-0](https://github.com/Map1en/VRCX-0)（v2.36.0），采用 GNU General Public License v3.0（GPLv3）授权，详见 [LICENSE](LICENSE)。上游的 `vrchat-output-log` 与 `vrchat-location` crate 另有 MIT / Apache-2.0 授权。
