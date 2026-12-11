# 项目重命名变更计划

## 变更日期
2026-12-11

## 变更分支
`feature/ai-audio-conversation`

---

## 一、重命名内容

### 1. kiki_web → kiki_flutter
**原因**: `kiki_web` 名称容易误解为纯 Web 项目，实际是 Flutter 多端项目（iOS/Android/Web）

### 2. kiki_product_html → kiki_product_site
**原因**: 语义化命名，`site` 比 `html` 更清晰表达"静态站点"的含义

### 保持不变
- `kiki_server` - Rust 后端
- `kiki_admin` - Vue 管理后台
- `kiki_ios` - Swift 原生 iOS

---

## 二、影响范围分析

### A. kiki_web → kiki_flutter 影响

#### 1. GitHub Actions (3个文件)
| 文件 | 路径 | 变更内容 |
|------|------|----------|
| CI 验证 | `.github/workflows/ci-validate.yml` | `working-directory: kiki_web` → `kiki_flutter` |
| Android 打包 | `.github/workflows/android-release.yml` | 多处路径：`kiki_web/` → `kiki_flutter/` |
| Copilot 指令 | `.github/copilot-instructions.md` | 文档引用路径更新 |

**详细变更**:
- `ci-validate.yml`: 
  - Flutter analyze 工作目录
  - Flutter test 工作目录
- `android-release.yml`:
  - 签名文件路径：`kiki_web/ci_release.jks`
  - key.properties 路径：`kiki_web/android/key.properties`
  - APK 路径：`kiki_web/build/app/outputs/...`
  - AAB 路径：`kiki_web/build/app/outputs/bundle/...`

#### 2. 脚本文件 (2个)
| 文件 | 路径 | 变更内容 |
|------|------|----------|
| Android 密钥配置 | `scripts/setup_android_secrets.sh` | `KEY_PROPS` 路径 |
| 部署准备脚本 | `scripts/deploy-release/step1-prepare.sh` | 无直接引用（通过 `kiki_server/.env`） |

#### 3. IDE 配置 (1个)
| 文件 | 路径 | 变更内容 |
|------|------|----------|
| VSCode 配置 | `.vscode/settings.json` | `cmake.sourceDirectory` 路径更新 |

#### 4. 文档文件 (4个)
| 文件 | 变更内容 |
|------|----------|
| `README.md` | 项目组成表格、架构说明 |
| `docs/PROJECT_RESTRUCTURE.md` | 目录结构示例 |
| `docs/stroke_order_completion_report.md` | 资源路径、命令示例 |
| `.github/skills/just-card-vocab-design/SKILL.md` | 卡片生成规则文档路径 |

#### 5. 架构文档引用
| 文件 | 变更内容 |
|------|----------|
| `docs/architecture/kiki_web_flutter_simplified_ddd_architecture.md` | 文件名保留（作为历史引用），内容提及 `kiki_web` 改为 `kiki_flutter` |
| `docs/architecture/kiki_web_flutter_simplified_ddd_implementation_guide.md` | 同上 |

**注意**: 架构文档文件名保留 `kiki_web` 前缀，避免破坏已有链接引用

#### 6. 子项目内部文档
`kiki_web/docs/` 目录下的所有文档路径保持不变（目录整体移动）

---

### B. kiki_product_html → kiki_product_site 影响

#### 1. GitHub Actions (1个文件)
| 文件 | 路径 | 变更内容 |
|------|------|----------|
| 产品站发布 | `.github/workflows/product-static-sites-release.yml` | `PRODUCT_SOURCE_DIR: kiki_product_html` → `kiki_product_site` |

#### 2. 脚本文件 (1个)
| 文件 | 路径 | 变更内容 |
|------|------|----------|
| 产品站部署 | `scripts/deploy-release/product-html-direct-deploy.sh` | 默认 `SOURCE_DIR` 和注释说明 |

#### 3. 文档文件 (2个)
| 文件 | 变更内容 |
|------|----------|
| `README.md` | 项目组成表格 |
| `docs/PROJECT_RESTRUCTURE.md` | 目录结构示例 |

---

## 三、不受影响的配置

### 1. Docker 相关
✅ `docker-compose.prod.yml` - 只引用 `kiki_server`、`kiki_admin`
✅ `kiki_server/Dockerfile` - 无跨目录引用
✅ `kiki_admin/Dockerfile` - 无跨目录引用

### 2. Nginx 配置
✅ `nginx/nginx.conf` - 无项目目录引用
✅ `nginx/conf.d/*.conf` - 无项目目录引用

### 3. 数据库
✅ `kiki_server/database/` - 路径保持不变

### 4. 本地开发脚本
✅ `scripts/local_dev/` - 需检查是否有硬编码路径

---

## 四、潜在风险检查

### 1. 开发者本地环境
⚠️ **影响**: 开发者本地 IDE 配置、`.vscode/` 工作区配置可能需要更新
- VSCode 工作区设置
- IDE 项目路径配置
- 本地构建脚本

### 2. CI/CD 缓存
⚠️ **影响**: GitHub Actions 缓存 key 可能包含路径
- Flutter pub cache
- Gradle cache (Android)
- 需检查 `.github/workflows/` 中的 `cache` 配置

### 3. 文档内部链接
⚠️ **影响**: Markdown 文档内的相对路径链接
- `kiki_web/docs/` 内部的文档互相引用
- 项目文档 `docs/` 中指向子项目的链接

### 4. Git 提交历史
✅ **无影响**: `git mv` 保留文件历史

---

## 五、执行检查清单

### 阶段 1: 重命名目录
- [ ] `git mv kiki_web kiki_flutter`
- [ ] `git mv kiki_product_html kiki_product_site`

### 阶段 2: 更新 GitHub Actions
- [ ] `.github/workflows/ci-validate.yml`
- [ ] `.github/workflows/android-release.yml`
- [ ] `.github/workflows/product-static-sites-release.yml`
- [ ] `.github/copilot-instructions.md`

### 阶段 3: 更新脚本
- [ ] `scripts/setup_android_secrets.sh`
- [ ] `scripts/deploy-release/product-html-direct-deploy.sh`
- [x] ~~检查 `scripts/local_dev/` 下所有脚本~~ (无引用)

### 阶段 3.5: 更新 IDE 配置
- [ ] `.vscode/settings.json` - 更新 `cmake.sourceDirectory` 路径

### 阶段 4: 更新文档
- [ ] `README.md`
- [ ] `docs/PROJECT_RESTRUCTURE.md`
- [ ] `docs/stroke_order_completion_report.md`
- [ ] `.github/skills/just-card-vocab-design/SKILL.md`
- [ ] `docs/architecture/*.md` (内容引用更新)

### 阶段 5: 检查遗漏
- [ ] 全局搜索 `kiki_web` (排除 `kiki_flutter` 目录内部)
- [ ] 全局搜索 `kiki_product_html`
- [ ] 检查 `.vscode/` 配置
- [ ] 检查 `.idea/` 配置（如果存在）

### 阶段 6: 验证
- [ ] 本地 Flutter analyze 通过
- [ ] 文档链接可访问
- [ ] GitHub Actions 语法检查通过
- [ ] 提交变更

---

## 六、回滚方案

如果重命名后出现问题：

```bash
# 回滚目录名
git mv kiki_flutter kiki_web
git mv kiki_product_site kiki_product_html

# 回滚配置文件
git checkout HEAD -- .github/ scripts/ docs/ README.md

# 重新提交
git add -A
git commit -m "revert: rollback project rename"
```

---

## 七、遗漏风险评估

### 高风险（必须检查）
1. ✅ GitHub Actions 路径
2. ✅ 部署脚本路径
3. ✅ **本地开发脚本** (`scripts/local_dev/`) - 已检查，无引用
4. ⚠️ **IDE 配置文件** (`.vscode/settings.json`) - **需要更新**: `cmake.sourceDirectory` 路径

### 中风险（建议检查）
5. ⚠️ **子项目内部文档** (`kiki_flutter/docs/`) - 可能有绝对路径引用
6. ⚠️ **测试文件** (`kiki_flutter/test/`) - 可能有路径硬编码
7. ⚠️ **配置文件** (`kiki_flutter/config/`) - 可能有路径引用

### 低风险（可选检查）
8. ⚠️ Git 钩子（`.git/hooks/`）
9. ⚠️ 子模块配置（`.gitmodules`）
10. ⚠️ 依赖管理文件（`pubspec.yaml`）- Flutter 项目名称

---

## 八、额外发现的引用（需补充检查）

执行以下命令进行全局搜索：

```bash
# 搜索 kiki_web 引用（排除目标目录本身）
grep -r "kiki_web" --exclude-dir=kiki_web --exclude-dir=.git \
  --include="*.sh" --include="*.yml" --include="*.yaml" \
  --include="*.json" --include="*.md" --include="*.conf" .

# 搜索 kiki_product_html 引用
grep -r "kiki_product_html" --exclude-dir=.git \
  --include="*.sh" --include="*.yml" --include="*.yaml" \
  --include="*.json" --include="*.md" .
```

---

## 九、执行后验证命令

```bash
# 1. 检查是否还有旧路径引用
grep -r "kiki_web[^_]" --exclude-dir=kiki_flutter --exclude-dir=.git .
grep -r "kiki_product_html" --exclude-dir=.git .

# 2. 验证 GitHub Actions 语法
gh workflow list

# 3. 本地 Flutter 检查
cd kiki_flutter && flutter analyze

# 4. 检查文档链接
find docs -name "*.md" -exec grep -l "kiki_web\|kiki_product_html" {} \;
```

---

## 十、建议执行时机

**推荐**: 在 `feature/ai-audio-conversation` 分支执行
- ✅ 不影响主分支
- ✅ 可以充分测试
- ✅ 合并前最后检查

**合并策略**: 
- 执行重命名 → 验证 → 提交
- 单独 PR 合并到 `kiki` 分支
- 通过 CI 验证后再合并到 `main`
