# cli-tools

在终端管理 **Codex** 和 **agy**（Antigravity CLI）账号，以及 Codex 本地会话。

```bash
ctools codex switch work
ctools agy switch personal
```

- 导入多个 **Codex 账号**，查看用量和额度，按名称、序号或剩余额度切换
- 切换账号后继续查看同一 Codex 目录里的**历史会话**
- 为账号库绑定 `CODEX_HOME`，也可在单次命令中指定目录
- 保存多个 **agy 账号**，按名称、序号或邮箱切换 agy 登录
- **桌面端**支持账号管理、用量统计和 API 反代。详见 [桌面使用指南](how%20to%20use.md)和 [API 反代文档](docs/api-proxy.md)

## 安装

构建需要 Rust stable。macOS 需要 Xcode Command Line Tools，Linux 需要 GTK 和 WebKit 开发依赖。使用 `ctools codex login` 时还需安装 Codex CLI。

```bash
./build.sh             # 构建并将 ctools 链接到 ~/.local/bin
ctools codex doctor    # 检查本机环境
```

也可以只编译原生 CLI。Windows 生成 `ctools.exe`。

```bash
cargo build --locked --release --manifest-path src-tauri/Cargo.toml --bin ctools
./src-tauri/target/release/ctools --help
```

## 快速开始

```bash
ctools codex import --current --label work    # 保存当前 Codex 登录
ctools codex login --label personal           # 登录并保存另一个 Codex 账号
ctools codex list                             # 查看已保存的 Codex 账号
ctools codex switch work                      # 按名称切换 Codex 账号
ctools agy import --label work                # 保存当前 agy 登录
ctools agy switch work                        # 切换 agy 账号
```

## 用法

```text
ctools codex <命令> [参数] [选项]
ctools agy <命令> [参数] [选项]
```

| 命令 | 说明 |
|---|---|
| `ctools codex list --refresh` | 列出账号并刷新额度 |
| `ctools codex switch 1` | 切换到列表中的第一个账号 |
| `ctools codex switch --best --launch` | 选择剩余额度更合适的账号并启动 Codex App |
| `ctools codex import ./auth.json` | 导入一个或多个账号文件，也可传目录 |
| `ctools codex export ./accounts.json` | 导出账号库 |
| `ctools codex delete work` | 删除指定账号，`--yes` 跳过确认 |
| `ctools codex usage work --cached` | 查看账号的缓存用量 |
| `ctools codex provider status` | 查看当前 provider 和本地历史统计 |
| `ctools codex provider sync` | 将本地历史的 provider 同步到当前配置 |
| `ctools codex switch work --preserve-local-projects --dry-run` | 预览本地项目随账号切换的变化 |
| `ctools codex tui` | 打开终端账号选择器 |
| `ctools codex doctor` / `ctools codex report` | 检查本机环境或输出完整诊断 |

agy 命令见 [agy 账号](#agy-账号)。运行 `ctools codex --help` 或 `ctools agy --help` 查看全部命令和参数。添加 `--json` 可在脚本中读取结构化结果。

## Codex 账号与本地会话

`ctools codex switch` 更新所选 Codex 目录中的 `auth.json` 和 `config.toml`，并将 `sessions/` 和 `archived_sessions/` 中的账号专属会话设为 `account_scoped: false`，覆盖 `.jsonl` 和 `.jsonl.zst`。使用同一目录的账号可以查看这些会话。会话更新失败时，终端会报告对应文件，JSON 输出可查看 `sessionScopeError`。

```bash
ctools codex bind "$HOME/.codex-work"                               # 为账号库保存目录
ctools codex switch work                                            # 使用已绑定的目录
ctools codex switch personal --codex-home "$HOME/.codex-personal"   # 覆盖本次使用的目录
ctools codex unbind                                                 # 移除绑定
```

目录绑定也适用于 `login`、`import --current`、`provider` 和 `tui`。启动 Codex CLI 时可用 `CODEX_HOME="$HOME/.codex-work" codex` 选择同一目录。

## agy 账号

`ctools agy` 支持 macOS 上的普通登录和统一登录。切换时按凭据类型选择 `gemini` 钥匙串中的 `antigravity` 或 `antigravity-unified` 条目，并同步 `~/.gemini/antigravity-unified-session` 标记。

```bash
ctools agy import --label work         # 保存当前 agy 登录
ctools agy import ./auth --label lab   # 导入凭据文件（agy 钥匙串中的 JSON）
ctools agy login --label personal      # 保存当前登录后打开 agy，登录另一个账号并退出 agy
ctools agy list                        # * 标记当前登录
ctools agy switch personal             # 按序号、名称或邮箱切换
ctools agy delete work                 # 删除已保存的账号，--yes 跳过确认
```

切换前会先保存 agy 刷新过的当前登录，未保存过的登录也会一并存入。切换后请重新打开 agy，用 `agy login --status` 核对账号。如果曾设置 `AGY_UNIFIED_LOGIN=false`，请先执行 `unset AGY_UNIFIED_LOGIN` 并移除 shell 配置中的对应设置，才能切换到统一登录账号。

## 配置

| 选项 | 说明 |
|---|---|
| `--data-dir <目录>` | 指定账号库和目录绑定的存放位置。默认与桌面端共用，macOS 上位于 `~/Library/Application Support/com.zzzyzh.cli-tools` |
| `--codex-home <目录>` | 仅用于 `ctools codex`，指定本次使用的 Codex 目录，优先于已保存的绑定和环境变量 |
| `CODEX_HOME` | 未指定或绑定目录时使用的环境变量，缺省为 `~/.codex` |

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
