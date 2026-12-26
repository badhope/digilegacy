DigiLegacy Windows 便携版
=========================
1. 解压整个文件夹到任意目录（不要只拖出 exe）。
2. 双击 Start-DigiLegacy.cmd。
   - 第一次会初始化数据目录：%LOCALAPPDATA%\DigiLegacy
   - 启动本机服务后自动打开浏览器：http://127.0.0.1:8787
   - 浏览器里会自动带上临时本机写令牌，只在当前标签页会话有效。
3. 要停止服务：双击 Stop-DigiLegacy.cmd，或关闭服务进程。
4. 备份与迁移：在界面「设置 → 安全与数据」下载备份 JSON / 检查点；
   数据与密钥都在 %LOCALAPPDATA%\DigiLegacy，卸载或换机前请先导出。

安全边界
- 默认只监听 127.0.0.1（仅本机可访问），不要直接把端口暴露到公网。
- 本机写令牌保存在 %LOCALAPPDATA%\DigiLegacy\etc\config.json；不要截图、投屏或转发带 #token 的地址。
- 需要异地家人通过链接领取时，请在防火墙/反向代理后配置 HTTPS，并在 etc\config.json 填入 publicUrl。
- 家人领取页是 bearer 链接（谁拿到谁能看）；不需要时请到交付页撤销，或优先使用离线家庭交接包。

命令行（可选）
- bin\digilegacy-cli.exe health --json
- 需要时先设置与 Start-DigiLegacy.ps1 相同的 DIGILEGACY_* 环境变量。
- 若 Windows Defender/杀毒软件拦截未签名 exe：请选择「仍要运行」；本包未做商业代码签名。
