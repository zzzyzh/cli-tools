# @zzzyzh/ctools

`ctools` 是 Codex Tools 的 npm 命令入口。

安装：

```bash
npm i -g @zzzyzh/ctools
```

使用：

```bash
ctools list --json
ctools bind "$HOME/.codex-work"
ctools switch 1
ctools unbind
ctools switch --best --launch
ctools login --label work
ctools import ./auth.json
ctools export ./accounts.json
ctools delete 1
ctools usage --cached --json
ctools provider status --json
ctools provider sync
ctools doctor --json
ctools report --json
ctools tui
ctools ui
```

说明：

- `ctools ui` 会打开本机已安装的 Codex Tools 桌面应用；如果没有安装桌面应用，请先从 GitHub Releases 安装。
- 如果安装时禁用了 optional dependencies，请重新安装：`npm i -g @zzzyzh/ctools --include=optional`。
