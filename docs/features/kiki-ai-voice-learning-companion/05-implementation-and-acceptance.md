# Kiki AI Voice 实现与验收记录

> 更新日期：2026-09-07  
> 分支：`codex/ai-voice`

## 已实现的首期闭环

- 首页登录后请求 Kiki 推荐，显示 Kiki 角色、字幕并播放统一音色。
- 接受推荐后复用现有场景详情接口和卡片路由。
- 卡片进入时创建教学会话，按服务端动作执行找图、笔顺、跟读和完成。
- 热点判断使用卡片结构化区域；分组区域保留父词条 ID，避免把视觉区域 ID 当成答案 ID。
- Android 使用 `MediaRecorder`、iOS 使用 `AVAudioRecorder` 录制单轮 M4A；App 不持有供应商密钥。
- 后端使用 Qwen ASR 识别，精确中英文答案优先走规则；只有模糊答案才调用 DeepSeek 分类。
- Kiki 话术统一经 CosyVoice 合成、24 小时 URL 缓存和字符限额；失败只降级为字幕。
- 会话、事件、学习 Memory、供应商用量和 TTS 缓存进入 PostgreSQL；不长期保存原始录音和完整对话。
- 会话级、用户日级和全局日级限制覆盖 ASR、TTS 和 LLM；总开关关闭时所有会话接口不可绕过。

## 启用顺序

1. 执行 `kiki_server/database/migrations/009_ai_voice_learning.sql`。
2. 在服务器 Secret 中设置 DashScope、Kiki Voice ID 和 DeepSeek Key；不得提交真实 Key。
3. 先保持 `KIKI_AI_VOICE_ENABLED=false` 部署并验证健康检查。
4. 准备 3 至 5 张具有热点、标准音频和笔顺标记的试验卡片。
5. 在测试环境开启开关，用 Android、iOS 真机完成授权、录音、弱网和退出测试。
6. 首批只对白名单测试账号开放，观察识别命中率、P95 延迟、日费用和降级率后再扩大。

## 自动验证结果

| 验证项 | 结果 |
|---|---|
| Rust `cargo check` | 通过；仅有 4 个既有未使用 import 警告 |
| Rust `cargo test ai_voice` | 8/8 通过 |
| Flutter `flutter analyze --no-pub` | 通过，无问题 |
| Flutter AI Voice 模型测试 | 2/2 通过 |
| Flutter 全量测试 | 有 2 个既有订阅日期/文案断言失败，与本功能无关 |
| Android arm64 Debug APK | 通过，产物位于 `kiki_web/build/app/outputs/flutter-apk/app-debug.apk` |
| iOS Simulator App | 通过，产物位于 `kiki_web/build/ios/iphonesimulator/Runner.app` |

首次 Android 全 ABI 构建曾因下载 Flutter x86_64 引擎时外部 TLS 握手失败；限定首期真机使用的 arm64 后，Java 原生录音通道及 APK 完整构建成功。

## 上线前人工验收

- Kiki 配音者已签署声音复刻和商业使用授权。
- 家长授权说明明确语音用途、处理方、保存周期和删除方式。
- 录音期间离开页面或 App 进入后台时立即停止收音。
- 相同幂等键重试不重复推进动作、记忆或供应商计费记录。
- Qwen/DeepSeek/CosyVoice 任一不可用时，原卡片点击、发音、笔顺和进度仍可使用。
- 使用儿童短语料分别测试中文、英文、中英混说及家庭噪声；目标词首次命中率达到需求门槛。
- 校验常见 Kiki 话术的音色、脸谱式语气和语速一致，不把词条标准发音误当 Kiki 对话音频。

## 当前边界

- 首期是按住说话的半双工交互，不支持打断 Kiki 或持续监听。
- 首页“说出想学什么”的语音搜索、打印练习单和家长 Memory 报告保留为下一增量，不阻塞首期卡片教学闭环。
- 星星继续由现有 `user_scene_progress` 与 `user_score_summary` 规则发放，AI 表只记录可审计的教学行为，不另建奖励事实源。
