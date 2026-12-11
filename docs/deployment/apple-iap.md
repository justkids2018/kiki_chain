# Hi Kiki 原生 iOS 订阅开通

## 代码与数据边界

- 原生客户端只通过 StoreKit 2 购买 `kiki_vip_monthly`、`kiki_vip_yearly`，使用 App Store 返回的本地化价格。服务端创建订单并生成 `app_account_token`，客户端购买时传给 StoreKit。
- 服务端以 Apple JWS 的证书链、Bundle ID、App ID、商品、账户标识和交易编号验单，按签名交易的 `expiresDate` 发放权益。客户端 `sandbox` 字段没有开通权限。
- 缺少 `APP_STORE_APPLE_ID` 时服务端会拒绝创建 iOS 内购订单，避免用户付款后无法完成验单。
- App 启动时读取当前权益并监听 StoreKit 交易更新；“恢复购买”会主动请求 App Store 同步。已验证的交易发送给后端；App Store Server Notifications V2 负责续费、到期和退款后的服务端同步。
- Flutter、Web 和 Android 支付仍需要各自的真实支付渠道；本次接口不会凭未经服务端验单的收据开通权益。

## App Store Connect 配置

1. 在 Apple Developer 账户确认 `com.just.kiki` 的 In-App Purchase capability；确认 App Store Connect 中的 App 与 Bundle ID 一致。
2. 完成 Paid Apps Agreement、税务及收款账户资料。没有这些配置，真实内购商品可能无法销售。
3. 建立一个自动续订订阅群组，在群组内创建 Product ID 为 `kiki_vip_monthly` 和 `kiki_vip_yearly` 的商品；设置各销售地区、价格、显示名称、说明以及审核截图。若提供试用期，以 App Store Connect 的设置为准。
4. 在 App Store Connect 的 App 信息中找到数字 Apple ID（不是 Team ID），在 GitHub 仓库 Variables 中设置 `APP_STORE_APPLE_ID`；本地发布则在 `kiki_server/.env` 中设置同名变量。发布流程将其传为后端的 `APP_STORE_APPLE_ID`；`APPLE_BUNDLE_ID` 默认为 `com.just.kiki`，如果将来改包名需同步修改。
5. 将 App Store Server Notifications V2 的生产和沙盒 URL 指向 `https://<服务端域名>/api/v1/mobile/subscriptions/apple/notifications`。确保公网 HTTPS 可访问并且不经过登录拦截。
6. 部署前先执行 `kiki_server/database/migrations/010_apple_iap.sql`（并遵循项目现有迁移顺序），再发布服务端。镜像须携带编译时嵌入的 Apple G2/G3 根证书（`kiki_server/certs/`）。最后发布包含新 StoreKit 流程的原生 iOS 包。

此变更将后端镜像构建阶段升级到 Rust 1.94，以满足验签库的最低编译版本；运行阶段仍沿用当前 Bookworm 镜像。回滚时须同时回滚服务端代码和镜像，保留新增迁移表，不删除历史交易数据。

## 上线核对

### 2026-10-25 配置核对记录

- 从成功的原生 iOS 上传任务 `37727316439` 中确认：App Store Connect API 对 `com.just.kiki` 返回应用 ID `6785341902`（HTTP 200）。
- 已设置并回读确认 GitHub 仓库变量 `APP_STORE_APPLE_ID=6785341902`。此配置只会随后续发布传入服务端，不会自动更新当前运行容器。
- 已通过 Chrome 登录并创建订阅群组 `Hi Kiki VIP`（群组 ID `22511975`）。
- 已创建月订阅 `kiki_vip_monthly`（Apple ID `6826780714`，1 month，人民币基准价 ¥9.90）与年订阅 `kiki_vip_yearly`（Apple ID `6826780899`，1 year upfront，人民币基准价 ¥88.00）；Apple 自动换算其他地区价格，已选择全部 175 个地区。
- 两个商品和群组均已保存简体中文、英语（美国）的展示名称；商品已保存对应权益说明。未提交审核，审核截图尚未上传。月、年商品当前分别在等级 1、2，正式提交前应调整为相同权益等级。
- Business 页面显示 Paid Apps Agreement 为 `Pending User Info`，尚未添加银行账户，U.S. Tax Questionnaire 为 `Missing Tax Info`；另提示有新的开发者协议待账户持有人接受。银行及税务资料由账户持有人填写，协议由本人审阅接受。中国大陆 State Council Decree No. 810 信息也显示缺失。
- 服务器通知地址尚未配置，需先完成服务端部署并确认 HTTPS 接口可达，再配置并验证通知。
- 本次内购代码和迁移尚未部署，真实沙盒购买、续订和退款流程尚未验收。

- 用 Sandbox Tester 分别购买月订阅、年订阅，确认 Apple 签名交易到期时间与服务端权益一致；退出登录重新登录并使用“恢复购买”。
- 在沙盒将续订周期加速，确认通知更新权益；测试退款或撤销后，权益应取消。
- 对无法找到对应订单的旧交易，需由客服核验 Apple 交易与账户归属后迁移；不能直接根据客户端提交的历史收据给任意账号开通。

Apple 官方参考：[配置内购](https://developer.apple.com/help/app-store-connect/configure-in-app-purchase-settings/overview-for-configuring-in-app-purchases/)、[服务器通知](https://developer.apple.com/documentation/AppStoreServerNotifications/receiving-app-store-server-notifications)、[App Store Server Library](https://developer.apple.com/documentation/appstoreserverapi/simplifying-your-implementation-by-using-the-app-store-server-library)。
