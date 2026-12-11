# Kiki AI Voice 接口

> 版本：V1.0  
> 更新日期：2026-09-06  
> 认证：全部接口要求用户 Bearer Token；用户身份从 Token 获取，客户端不得代传其他用户标识。

## 接口总览

| 接口 | 方法 | 路径 | 用户操作 |
|---|---|---|---|
| 获取首页推荐 | GET | `/api/v1/mobile/ai-voice/recommendation` | 进入首页或更换推荐 |
| 创建学习会话 | POST | `/api/v1/mobile/ai-voice/sessions` | 确认进入学习卡片 |
| 提交学习事件 | POST | `/api/v1/mobile/ai-voice/sessions/{session_id}/events` | 点击热点、完成笔顺或跳过任务 |
| 提交语音回答 | POST | `/api/v1/mobile/ai-voice/sessions/{session_id}/voice` | 点击麦克风完成一轮回答 |
| 获取会话状态 | GET | `/api/v1/mobile/ai-voice/sessions/{session_id}` | App 恢复或请求结果不确定 |
| 结束学习会话 | POST | `/api/v1/mobile/ai-voice/sessions/{session_id}/finish` | 完成或退出学习 |

所有改变状态的请求必须携带 `Idempotency-Key` 请求头。相同用户、路径和 Key 的重试返回第一次成功结果，不重复推进任务或发放奖励。

## 通用教学动作

| 字段 | 类型 | 说明 |
|---|---|---|
| action_id | string | 本次动作唯一标识 |
| sequence | integer | 会话内递增序号，客户端只执行最新序号 |
| type | string | `ask_tap`、`ask_speak`、`show_word`、`play_audio`、`play_stroke`、`highlight`、`complete` |
| target_item_id | string/null | 当前卡片词条标识 |
| text | string | Kiki 字幕，已通过儿童安全检查 |
| audio_url | string/null | 固定或动态 Kiki 音频地址 |
| allowed_events | array | 当前动作允许客户端提交的事件类型 |
| fallback | boolean | 是否为外部服务失败后的固定动作 |

## 获取首页推荐

**请求**：`GET /api/v1/mobile/ai-voice/recommendation?exclude_scene_id=...`

| 参数 | 位置 | 必填 | 说明 |
|---|---|---|---|
| exclude_scene_id | 查询 | 否 | 更换推荐时排除刚拒绝的卡片 |
| preferred_language | 查询 | 否 | `zh`、`en` 或 `bilingual` |

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| enabled | boolean | 当前用户是否启用 AI Voice |
| scene | object/null | 已发布且可访问的推荐卡片摘要 |
| reason | string | 推荐原因 |
| greeting_text | string | Kiki 首页字幕 |
| greeting_audio_url | string/null | 问候音频；为空时客户端仅显示字幕 |
| mode | string | `ai`、`rules` 或 `disabled` |

没有可靠推荐时返回成功，`scene` 为 null，客户端保留原有主题浏览。

## 创建学习会话

**请求**：`POST /api/v1/mobile/ai-voice/sessions`

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| scene_id | string | 是 | 已确认进入的卡片 |
| entry | string | 是 | `recommendation`、`voice_search` 或 `manual` |
| preferred_language | string | 否 | 默认 `bilingual` |

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| session_id | string | 学习会话标识 |
| status | string | `active` |
| scene_id | string | 当前卡片 |
| action | object | 首个通用教学动作 |
| expires_at | string | 无操作自动结束时间 |

卡片不存在、不可访问或没有有效词条时返回 404 或 422，不创建空会话。

## 提交学习事件

**请求**：`POST /api/v1/mobile/ai-voice/sessions/{session_id}/events`

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| action_id | string | 是 | 事件对应的当前动作 |
| event_type | string | 是 | `tap_correct`、`tap_wrong`、`tap_empty`、`stroke_viewed`、`writing_started`、`skip` |
| item_id | string | 否 | 点击或学习的词条 |
| client_occurred_at | string | 否 | 客户端发生时间，仅用于分析 |

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| accepted | boolean | 是否接纳该事件 |
| result | string | `correct`、`incorrect`、`uncertain`、`completed` 或 `skipped` |
| action | object | 下一教学动作 |
| mastery_score | integer/null | 当前目标词条的掌握度 |

服务器验证会话归属、动作序号、允许事件和目标词条。模型建议不能覆盖明确的热点结果。

## 提交语音回答

**请求**：`POST /api/v1/mobile/ai-voice/sessions/{session_id}/voice`

请求类型为 `multipart/form-data`。

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| audio | file | 是 | 单轮短音频，最大 2 MB、最长 15 秒 |
| action_id | string | 是 | 当前等待语音的动作 |
| duration_ms | integer | 是 | 客户端录音时长 |
| format | string | 是 | `wav`、`mp3`、`m4a` 或 `ogg`；当前 Android/iOS 客户端统一上传单声道 M4A |

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| transcript | string | 脱敏后的识别文本，仅返回当前客户端 |
| confidence | number/null | 供应商提供时返回 |
| answer | string | `correct`、`incorrect` 或 `uncertain` |
| action | object | 反馈或下一教学动作 |
| mastery_score | integer/null | 当前目标词条的掌握度 |
| degraded | boolean | 是否因外部语音服务不可用而降级 |

音频不得进入普通请求体日志。日志只记录会话、时长、字节数、供应商、延迟和结果类型；识别完成后默认不长期保存原始音频。

## 获取会话状态

**请求**：`GET /api/v1/mobile/ai-voice/sessions/{session_id}`

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| session_id | string | 会话标识 |
| status | string | `active`、`completed`、`expired` 或 `cancelled` |
| scene_id | string | 当前卡片 |
| target_item | object/null | 当前目标 |
| action | object/null | 当前有效动作 |
| progress | object | 已确认学习结果 |

只能读取当前登录用户自己的会话。

## 结束学习会话

**请求**：`POST /api/v1/mobile/ai-voice/sessions/{session_id}/finish`

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| reason | string | 是 | `completed`、`user_exit`、`app_background` 或 `timeout` |

**成功响应数据**：

| 字段 | 类型 | 说明 |
|---|---|---|
| status | string | `completed` 或 `cancelled` |
| summary | object | 结构化学习总结 |
| stars | integer | 服务器按现有规则确认的星星数 |
| next_recommendation | object/null | 下一学习建议 |
| closing_text | string | Kiki 结束字幕 |
| closing_audio_url | string/null | 结束音频 |

重复结束同一会话返回相同总结，不重复更新星星。

## 错误码

| HTTP | errorcode | 说明 | 客户端处理 |
|---|---:|---|---|
| 400 | 100 | 参数或音频格式错误 | 提示重试 |
| 401 | 202 | Token 无效 | 重新登录 |
| 404 | 201 | 卡片或会话不存在 | 返回原学习入口 |
| 409 | 300 | 动作过期或状态冲突 | 获取最新会话状态 |
| 413 | 102 | 音频超过大小限制 | 提示缩短回答 |
| 422 | 103 | 卡片数据不支持 AI 教学 | 使用原卡片模式 |
| 429 | 301 | 用户或全局额度已用完 | 使用固定教学流程 |
| 502 | 502 | 外部 AI 或语音服务失败 | 使用服务端返回的降级动作 |

## 版本记录

| 版本 | 日期 | 说明 |
|---|---|---|
| V1.0 | 2026-09-06 | 首次定义首页推荐、会话、事件、语音、恢复和结束契约 |
