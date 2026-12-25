//! 市场浏览、搜索和安装（含下钻的发布者详情页，`PageId::PublisherDetail`）。
//!
//! 产品壳里的市场页是 [`view::MarketplacePage`]，发布者详情页是
//! [`publisher::view::PublisherPage`]（它内嵌一块下钻仓库用的市场板面，同
//! [`progress::Jobs`] 和域桥）。域数据、读侧状态机、翻译队列和词典（`bridge` /
//! `real_data` / `types` / `read_side` / `detail_state` / `detail_translate` /
//! `translate_queue` / `market_strings` / `board_state` / `card_state`）不碰界面
//! 框架，原样从 Kit 搬来；卡片描述翻译（Kit 的 `translation::CardTranslations`）
//! 在 `card_translations`（可能与 my_skills 的 skill_cards 移植重复）；视图按页面
//! 模型重写。页面交给壳的那一面 ([`crate::shell::PageHost`]) 在 `host`。

pub(crate) mod board_state;
pub(crate) mod bridge;
pub(crate) mod card_state;
pub(crate) mod card_translations;
pub(crate) mod detail_state;
pub(crate) mod detail_translate;
pub(crate) mod host;
pub(crate) mod load;
pub(crate) mod market_strings;
pub(crate) mod progress;
pub(crate) mod publisher;
pub(crate) mod read_side;
pub(crate) mod real_data;
pub(crate) mod skeleton;
pub(crate) mod translate_queue;
pub(crate) mod types;
pub(crate) mod view;

pub(crate) use view::MarketplacePage;
pub(crate) use publisher::view::PublisherPage;

#[cfg(test)]
mod fake_bridge;
/// `pub(crate)`：壳的跨页夹具（`shell/tests_pages.rs`）经这里取 `fake_host`。
#[cfg(test)]
pub(crate) mod tests;
