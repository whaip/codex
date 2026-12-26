# Codex 自动检索 HMR（Windows x64）

先安装 HMR Connector 并确认其可访问知识空间。退出 Codex，双击 Install-HMR.cmd，重启并在 /hooks 审查并信任 HMR recall。使用 CODEX_HOME，未设置时使用 D:\codex-home。要求 runtime\hmr\active.json、Connector 私有 Python（路径无空格）及当前用户的 DPAPI 密钥。无需替换可用的 Codex。要试用随包的 codex.exe，请放在独立目录，避免覆盖正在运行的 CLI 和共享 daemon。

启用后，每次主会话提交文本时会向当前 HMR 空间 HTTPS /api/v1/query 发送最多前 1500 字符。结果作为不可信参考材料进入模型上下文，可能随会话保留并发给模型提供方。对敏感任务用 [no-hmr] 前缀跳过，简单凭据过滤无法识别所有敏感内容。不会读取会话文件、写记忆或触发学习。命令、空输入和子代理跳过。网络或凭据故障时继续原请求。

默认检索 3 条，关闭向量检索和图谱扩展，每条最多 750 字。可在主目录 hmr-recall/settings.json 调整 semantic、graph_hops、limit、timeout 或设置 enabled=false。网络超时默认 1.5 秒，Hook 超时 4 秒。双击 Remove-HMR.cmd 移除本包注册的命令，保留设置和其他 Hook。配置更新前生成 .bak-* 副本，请妥善保管。

升级官方 Codex 时保留用户主目录和 Connector。依赖 UserPromptSubmit 标准输入与 hookSpecificOutput.additionalContext 响应。若事件接口或信任策略改变，请重新在 /hooks 核对。官方二进制是否支持 Chat Completions 取决于其自身版本。用一个已知知识库中有答案的问题测试，再用 [no-hmr] 对照并检查 HMR 访问日志。
