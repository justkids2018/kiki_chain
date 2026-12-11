# 项目架构整理记录

## 整理日期
2026-12-11

## 整理分支
`feature/ai-audio-conversation`

## 执行的整理操作

### 1. 文档目录统一
- **问题**：`doc/` 和 `docs/` 并存
- **操作**：合并 `doc/features/` → `docs/features/`，删除 `doc/`
- **结果**：统一使用 `docs/` 作为项目文档根目录

### 2. 密钥目录统一
- **问题**：`key/`、`local-secrets/`、`stl_config_key/` 三个密钥目录分散
- **操作**：
  - 创建 `.secrets/` 统一目录
  - 子目录：`certificates/`、`keys/`、`configs/`
  - 迁移所有密钥文件
  - 删除旧目录
- **结果**：密钥集中管理，`.gitignore` 已添加 `.secrets/`

### 3. 临时文件清理
- **删除**：`flutter_01.log`、`scripts.zip`
- **结果**：根目录整洁

### 4. .gitignore 更新
新增忽略规则：
```
.secrets/
workspace/
*.log
.swiftpm/
```

## 当前目录结构

```
kiki_chain/
├── .secrets/           # 🆕 统一密钥管理（已忽略）
│   ├── certificates/
│   ├── keys/
│   └── configs/
├── docs/               # ✅ 唯一文档根目录
│   ├── api/
│   ├── architecture/
│   ├── deployment/
│   ├── engineering/
│   ├── features/
│   └── business/
├── kiki_flutter/          # Flutter App
├── kiki_ios/          # Swift 原生 iOS
├── kiki_server/       # Rust 后端
├── kiki_admin/        # Vue 管理后台
├── kiki_product_site/ # 静态官网
├── nginx/
├── scripts/
└── workspace/         # 工作区（已忽略）
```

## 待解决问题

### 高优先级
1. **iOS 双轨道命名冲突**
   - `kiki_flutter/ios/` - Flutter 生成的 iOS
   - `kiki_ios/` - Swift 原生 iOS
   - 建议：明确是保留 Flutter iOS 还是原生 iOS，或两者收敛

2. **子项目文档分散**
   - `kiki_flutter/docs/` 与根 `docs/` 边界模糊
   - 建议：制定文档分层规则（API 契约 vs 实现细节）

### 中优先级
3. **未提交的 AI 语音功能**
   - 代码已完成但未提交
   - 包括：后端 use_cases、前端 controller、API 文档

4. **workspace/ 用途不明**
   - 已加入 .gitignore
   - 需明确用途或删除

## 下一步建议

### 立即执行
1. ✅ 提交本次整理到 `feature/ai-audio-conversation`
2. 🔲 提交 AI 语音功能代码
3. 🔲 在此分支上开发音频对话功能

### 中期规划
4. 🔲 评估是否需要完整重组（`apps/`、`backend/`、`infrastructure/` 分层）
5. 🔲 iOS 双轨道收敛策略
6. 🔲 子项目文档边界明确化

## 参考文档
- [架构设计](architecture/kiki_flutter_flutter_simplified_ddd_architecture.md)
- [工程体系](engineering/README.md)
- [API 开发规范](../AGENTS.md)
