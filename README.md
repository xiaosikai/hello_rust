# Rust 三个示例项目

这个仓库是一个 Cargo workspace，包含以下可执行项目：

| 项目 | 领域 | 运行命令 |
| --- | --- | --- |
| `ratatui_demo` | 终端 UI | `cargo run -p ratatui_demo` |
| `axum_demo` | Web 后端 | `cargo run -p axum_demo` |
| `bevy_demo` | 游戏引擎 | `cargo run -p bevy_demo` |

## 测试 Axum 服务

```bash
curl http://localhost:3000/
curl http://localhost:3000/users/42
```

`ratatui_demo` 启动后按 `+` 加一、按 `-` 减一、按 `q` 退出。
`bevy_demo` 是一个完整贪吃蛇游戏：

- 使用方向键或 `WASD` 控制蛇移动，`P` 暂停，`M` 返回菜单。
- 绿色食物加 1 节，金色食物加 2 节，紫色食物减 1 节；蛇身最短保留 2 节。
- 共 5 个关卡，每关有独立障碍和通关分数；通关后按 `N` 进入下一关。
- 菜单中按 `1/2/3` 选择 Easy/Normal/Hard，左右方向键选择已解锁关卡。
 - 启动后显示主菜单：`Enter/Space` 继续存档，`N` 新开一局，`Q` 或 `Esc` 退出。
- 游戏内 HUD 会实时显示关卡、难度、分数、通关进度、蛇身长度和最高分。
- 按 `P` 暂停；暂停、失败、过关和通关界面都支持继续、重开、返回主菜单或退出。
 - 分数按难度分别记录最高分，进度和设置会自动保存。

存档使用 JSON 文件，位置为：

```text
macOS: ~/Library/Application Support/hello_rust/bevy_snake/save.json
Linux: ~/.local/share/hello_rust/bevy_snake/save.json
Windows: %LOCALAPPDATA%\hello_rust\bevy_snake\save.json
```

选择 JSON 而不是 SQLite，是因为当前只保存一个玩家档案，数据小、结构简单，JSON 无需数据库引擎和迁移成本；以后如果要保存大量排行榜并按条件查询，再迁移 SQLite 更合适。

`bevy_demo` 首次编译时间较长。如果要快速检查所有项目，可以运行：

```bash
cargo check --workspace
```

## Windows 打包

在 Windows 机器上安装 Rust 后，可以直接运行：

```powershell
powershell -ExecutionPolicy Bypass -File .\bevy_demo\scripts\package-windows.ps1
```

打包结果会生成到：

```text
dist/bevy_demo-windows-x64.zip
```

如果仓库已推送到 GitHub，也可以手动触发 `.github/workflows/windows-package.yml` 中的 `Windows package` 工作流，自动生成 Windows x64 压缩包。
