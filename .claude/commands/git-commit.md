根据当前 git 暂存区（staged）的变更，生成一条简洁的 commit 信息并提交。

## 步骤

1. 运行 `git diff --cached --stat` 和 `git diff --cached` 查看暂存区变更。如果暂存区为空，则改为查看工作区变更（`git diff`），并提示用户先 stage 文件。
2. 分析变更内容，按照下方规范生成 commit 信息。
3. 将生成的 commit 信息展示给用户确认后再提交。

## Commit 信息规范

### 格式

```
<type>(<scope>): <subject>

<body>（可选）
```

### Type（必选）

| type     | 含义                                       |
| -------- | ------------------------------------------ |
| feat     | 新功能、新协议支持、新 API 端点            |
| fix      | Bug 修复                                   |
| refactor | 重构（不改变外部行为）                     |
| perf     | 性能优化（GOP 缓存、零拷贝等）            |
| docs     | 文档变更（guide.md、examples.md 等）       |
| test     | 测试相关                                   |
| chore    | 构建、CI、依赖、配置等杂项                 |
| style    | 代码格式（不影响逻辑）                     |

### Scope（可选，推荐填写）

使用 crate 短名，去掉 `aeromiku-` 前缀。多 crate 变更时用逗号分隔或用更高层级的 scope。

常见 scope：
- `core` — aeromiku-core（共享类型、AvPacket、API 模型）
- `bin` — aeromiku-bin（服务入口、CLI、配置）
- `control` — aeromiku-control（HTTP 控制 API、路由）
- `rtmp` — aeromiku-rtmp
- `rtsp` — aeromiku-rtsp
- `hls` — aeromiku-hls
- `http-flv` — aeromiku-http-flv
- `http-ts` — aeromiku-http-ts
- `remux` — aeromiku-remux（转封装、GOP 缓存）
- `codecs` — aeromiku-codecs（AAC、H.264/H.265）
- `gb28181` — aeromiku-gb28181
- `mpegts` — aeromiku-mpegts
- `rtp` — aeromiku-rtp-rtcp
- `sdp` — aeromiku-sdp
- `runtime` — aeromiku-runtime
- `deps` — Cargo.toml / Cargo.lock 依赖变更
- `api` — REST API 相关（跨 control + core 的 API 变更）

如果变更跨越多个不相关的 crate，可省略 scope 或写为上层概念（如 `ingest`、`output`、`api`）。

### Subject（必选）

- 英文，全小写，祈使语气（add / fix / remove …）
- 不超过 50 字符
- 不以句号结尾
- 描述"做了什么"而非"怎么做的"

### Body（可选）

- 当变更较复杂或需要解释 **为什么** 时添加
- 用空行与 subject 分隔
- 每行不超过 72 字符
- 可用 `-` 列出要点

## 示例

```
feat(control): add vision ai analysis endpoints
```

```
refactor(control,core): split monolithic http_api into modular api structure

- Extract livestream and visionai endpoints into separate modules
- Move shared API models to aeromiku-core/api_model
- Add configurable routing layer
```

```
fix(rtmp): handle chunk size negotiation for large payloads
```

```
perf(remux): reduce gop cache memory allocation with pre-sized ring buffer
```

```
chore(deps): bump tokio to 1.38 and update workspace dependencies
```

```
docs: update guide with gb28181 configuration examples
```
