# 玻璃小组件 (GlassWidget)

面向 Windows 10 / 11 的桌面效率工具集：毛玻璃悬浮窗、系统监控、任务栏透明、桌面格子整理和双显卡模式切换。原生 Rust + Win32 实现，零第三方 Rust 依赖。

## 功能

- **右侧悬浮窗**：可拖动 / 收起的毛玻璃工具栏，右键打开设置菜单；支持「仅在桌面时弹出」「开机自启」等。
- **系统监控**：CPU / 内存 / GPU / 显存占用悬浮面板（NVIDIA 走 NVML，其他显卡回退 DXGI + PDH 性能计数器）。
- **任务栏透明**：Windows 11 下通过 XAML 钩子修改任务栏背景（支持默认 / 不透明 / 透明 / 模糊 / 亚克力及色调、不透明度），按桌面 / 最大化 / 开始菜单等状态分别配置；Windows 10 走传统方案。
- **桌面整理**：桌面格子、映射目录格子、一键整理、隐藏桌面图标、定时整理、固定到任务栏等；`Ctrl+Alt+D` 隐藏 / 显示全部格子。
- **显卡模式切换**：部分双显卡笔记本（NVIDIA / AMD / Intel 平台，支持厂商控制台脚本、通用 PnP 启停或 UEFI 切换）可在核显 / 独显模式间热切换或重启切换；不支持的机器会给出提示。

## 系统要求

- Windows 10 / 11（64 位）
- 运行无需管理员权限；安装器默认装到 `%LOCALAPPDATA%\Programs\玻璃小组件`
- 任务栏透明在 Windows 11（build 22000+）效果最佳，依赖系统内部 XAML 诊断接口，系统大版本更新后可能失效
- 显卡模式切换仅适用于支持的双显卡机型，不支持时会提示并取消

## 实测环境

以下为开发与实机验证环境（其他 Windows 10 / 11 64 位机器也可使用，缺少对应硬件或系统能力时会降级或提示）：

- 机型：机械革命 翼龙15 Pro（MECHREVO Yilong15Pro Series GM5HG7A）
- 系统：Windows 11 专业版 23H2（Build 22631）
- 处理器 / 核显：AMD Ryzen 7 8845H（Radeon 780M Graphics）
- 独立显卡：NVIDIA GeForce RTX 4070 Laptop GPU
- 屏幕：2560×1600，缩放 175%

## 目录结构

```
.
├── source/
│   ├── ft_taskbar/          # 任务栏 XAML 钩子 DLL（C++/WinRT）+ build.bat
│   ├── rust/                # 主程序 floating-tools（Rust）
│   ├── setup/               # 安装程序 floating-tools-setup（Rust）
│   ├── assets/              # 图标、Pin-Taskbar.ps1 及其许可证
│   └── 显卡模式切换.ps1       # 显卡模式切换脚本
├── installer/               # 安装包输出目录（setup.exe 未入库）
└── .gitignore
```

## 构建

环境要求：

- Rust stable（MSVC 工具链，建议 1.82+）
- Visual Studio Build Tools（勾选「使用 C++ 的桌面开发」工作负载）
- Windows 10/11 SDK（含 C++/WinRT 头文件 `cppwinrt\winrt\base.h`）

构建脚本会自动查找工具链，也可用环境变量覆盖：

| 变量 | 作用 |
| --- | --- |
| `VCVARS_ENV` | 指定 `vcvars64.bat` 路径 |
| `WindowsSdkDir` | 指定 Windows SDK 根目录 |
| `RC` | 指定 `rc.exe` 路径（编译 `.rc` 资源） |

步骤（顺序不可颠倒，后一步内嵌前一步的产物）：

```bat
:: 1) 编译任务栏钩子，生成 source\ft_taskbar.dll
cd source\ft_taskbar
build.bat

:: 2) 编译主程序（内嵌 ft_taskbar.dll）
cd ..\rust
cargo build --release
:: 将 target\release\floating-tools.exe 复制为 source\玻璃小组件.exe

:: 3) 打包安装程序（可选，内嵌 source\玻璃小组件.exe 与 显卡模式切换.ps1）
cd ..\setup
cargo build --release
:: 将 target\release\floating-tools-setup.exe 复制为 installer\setup.exe
```

## 配置与数据位置

- 配置与数据文件（`玻璃小组件.cfg`、`.boxes`、`.diconse`、`.openstats`、`.hidden`、`.unboxed`）保存在程序 exe 同目录，因此请安装 / 放到当前用户有写入权限的目录（默认安装路径即可）。
- 日志：`%TEMP%\玻璃小组件.log`、`%TEMP%\ft_taskbar.log`
- 运行期缓存（任务栏钩子 DLL、Pin-Taskbar 脚本及许可证）：`%LOCALAPPDATA%\FloatingTools\`
- 显卡模式切换会注册计划任务 `SleepScreenTool-GpuMode`（首次切换时触发一次 UAC）。

## 许可

本项目自有代码以 [MIT License](LICENSE) 发布。

例外：`source/assets/Pin-Taskbar.ps1` 为第三方脚本（Pin-Taskbar，作者 Léo GILLET / Freenitial），遵循 [Pin-Taskbar License](source/assets/Pin-Taskbar.LICENCE)，仅允许个人 / 教育 / 非商业用途，商业使用需另行获得作者授权。程序运行时若使用「固定到任务栏」功能，会在 `%LOCALAPPDATA%\FloatingTools\` 一并释放该脚本及其许可证文本。
