# cli-tools

在终端管理 **Codex** 账号，切换账号后继续查看同一目录下的本地会话。

```bash
ctools switch work
```

- **多账号**：导入账号、查看额度，按名称、序号或可用额度切换。
- **绑定目录**：为账号库保存一个 `CODEX_HOME`，也可以在单次命令中指定目录。
- **共享本地历史**：切换成功后把所选目录内的会话标记为 `account_scoped: false`。同一台机器上使用该目录的不同 Codex 账号都可以看到这些会话。
- **桌面端**：保留 Codex Tools 的账号管理、用量统计和 API 反代。详见 [桌面使用指南](how%20to%20use.md)和 [API 反代文档](docs/api-proxy.md)。

## 安装

在 macOS 或 Linux 上运行仓库里的构建脚本。需要 Rust stable。macOS 需要 Xcode Command Line Tools，Linux 需要 GTK 和 WebKit 开发依赖。

```bash
./build.sh
ctools doctor
```

脚本会将 `ctools` 链接到 `~/.local/bin`。也可以只编译原生 CLI，Windows 生成 `ctools.exe`。

```bash
cargo build --locked --release --manifest-path src-tauri/Cargo.toml --bin ctools
./src-tauri/target/release/ctools --help
```

## 快速开始

```bash
ctools import --current --label work      # 保存当前 Codex 登录
ctools login --label personal             # 调用 codex login 并保存新账号
ctools list
ctools switch work
```

`ctools switch` 会更新所选目录中的 `auth.json`、`config.toml` 和已有会话的可见范围。会话扫描覆盖 `sessions/` 和 `archived_sessions/`，包括 `.jsonl` 和 `.jsonl.zst`。终端会报告更新失败的文件。使用 `--json` 时可读取 `sessionScopeError`。

## 绑定 CODEX_HOME

```bash
ctools bind "$HOME/.codex-work"
ctools doctor
ctools switch work
ctools switch personal --codex-home "$HOME/.codex-personal"
ctools unbind
```

目录优先级依次为 `--codex-home`、已保存的绑定、环境变量 `CODEX_HOME` 和 `~/.codex`。绑定随账号库保存，也适用于 `ctools login`、`import --current`、`provider` 和 `tui`。想在同一目录启动 Codex CLI 时，使用 `CODEX_HOME="$HOME/.codex-work" codex`。

用 `--data-dir <目录>` 可以指定另一份账号库和绑定。默认账号库与 Codex Tools 桌面端共用，macOS 上位于 `~/Library/Application Support/com.carry.codex-tools`。

## 用法

| 命令 | 说明 |
|---|---|
| `ctools list --refresh` | 列出账号并刷新额度 |
| `ctools switch 1` | 切换到列表中的第一个账号 |
| `ctools switch --best --launch` | 选择剩余额度更合适的账号并启动 Codex App |
| `ctools import ./auth.json` | 导入一个或多个账号文件，也可传目录 |
| `ctools export ./accounts.json` | 导出账号库 |
| `ctools delete work` | 删除指定账号，`--yes` 跳过确认 |
| `ctools usage work --cached` | 查看账号的缓存用量 |
| `ctools provider status` | 查看当前 provider 和本地历史统计 |
| `ctools provider sync` | 将本地历史的 provider 同步到当前配置 |
| `ctools switch work --preserve-local-projects --dry-run` | 预览本地项目随账号切换的变化 |
| `ctools tui` | 打开终端账号选择器 |
| `ctools doctor` / `ctools report` | 检查本机环境或输出完整诊断 |

在脚本中添加 `--json` 可读取结构化结果。运行 `ctools <命令> --help` 查看该命令的参数。

## 开发

```bash
npm ci
npm run tauri dev
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```

## Cite

```bibtex
@software{cli_tools_2026,
  author = {{cli-tools contributors}},
  title  = {cli-tools},
  year   = {2026},
  url    = {https://github.com/zzzyzh/cli-tools}
}
```

## License

This project is released under the [MIT License](https://github.com/zzzyzh/cli-tools/blob/main/LICENSE). Third-party dependencies, pretrained weights, and datasets remain subject to their respective licenses.
