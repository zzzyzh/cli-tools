# @zzzyzh/ctools

`ctools` 是 Codex Tools 的 npm 命令入口。

安装：

```bash
npm i -g @zzzyzh/ctools
```

使用：

```bash
ctools codex list --json
ctools codex bind "$HOME/.codex-work"
ctools codex switch 1
ctools codex unbind
ctools codex switch --best --launch
ctools codex login --label work
ctools codex import ./auth.json
ctools codex export ./accounts.json
ctools codex delete 1
ctools codex usage --cached --json
ctools codex provider status --json
ctools codex provider sync
ctools codex doctor --json
ctools codex report --json
ctools codex tui
ctools agy list
ctools agy import --label work
ctools agy switch work
ctools ui
```

说明：

- `ctools ui` 会打开本机已安装的 Codex Tools 桌面应用；如果没有安装桌面应用，请先从 GitHub Releases 安装。
- 如果安装时禁用了 optional dependencies，请重新安装：`npm i -g @zzzyzh/ctools --include=optional`。
