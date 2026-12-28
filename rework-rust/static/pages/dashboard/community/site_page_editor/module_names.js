// The names, the icons and the summaries of the bot's modules a page shows
// (`siteBlocks.ts` of the Svelte dashboard, types removed).
import { normalizeModuleConfig } from 'kotbo/site';
import { m } from './texts.js';

export const MODULE_ICONS = {
  staff: 'users',
  rules: 'scroll',
  news: 'newspaper',
  partners: 'handshake',
  serverStats: 'chart',
  keyStats: 'activity',
  appeal: 'gavel',
  recruitment: 'user-plus',
  form: 'clipboard',
  ticket: 'ticket',
  suggestions: 'lightbulb',
  leaderboard: 'trophy',
  clans: 'shield',
  giveaways: 'gift',
  events: 'calendar',
  seasons: 'calendar-range',
  marketplace: 'cart',
  starboard: 'star',
  birthdays: 'gift',
  tournament: 'trophy',
  vote: 'vote',
  voteLeaderboard: 'trophy',
  profile: 'user',
  memberSettings: 'bell',
  memberRewards: 'coins',
  memberInventory: 'package',
  memberQuests: 'list-checks',
  memberApplications: 'clipboard',
  memberApp: 'app-grid',
  changelog: 'history',
  wikiIndex: 'book',
  blogList: 'pen',
  search: 'search',
  pulse: 'activity',
  members: 'users-round',
  join: 'login',
  voice: 'volume',
  channelFeed: 'message',
};
export function moduleLabel(key) {
  const labels = {
    staff: () => m.ste_block_staff(),
    rules: () => m.ste_block_rules(),
    news: () => m.ste_block_news(),
    partners: () => m.ste_block_partners(),
    serverStats: () => m.ste_block_serverStats(),
    keyStats: () => m.ste_block_keyStats(),
    appeal: () => m.ste_block_appeal(),
    recruitment: () => m.ste_block_recruitment(),
    form: () => m.ste_block_form(),
    ticket: () => m.ste_block_ticket(),
    suggestions: () => m.ste_block_suggestions(),
    leaderboard: () => m.ste_block_leaderboard(),
    clans: () => m.ste_block_clans(),
    giveaways: () => m.ste_block_giveaways(),
    events: () => m.ste_block_events(),
    seasons: () => m.ste_block_seasons(),
    marketplace: () => m.ste_block_marketplace(),
    starboard: () => m.ste_block_starboard(),
    birthdays: () => m.ste_block_birthdays(),
    tournament: () => m.ste_block_tournament(),
    vote: () => m.ste_block_vote(),
    voteLeaderboard: () => m.ste_block_voteLeaderboard(),
    profile: () => m.ste_block_profile(),
    memberSettings: () => m.ste_block_memberSettings(),
    memberRewards: () => m.ste_block_memberRewards(),
    memberInventory: () => m.ste_block_memberInventory(),
    memberQuests: () => m.ste_block_memberQuests(),
    memberApplications: () => m.ste_block_memberApplications(),
    memberApp: () => m.ste_block_memberApp(),
    changelog: () => m.ste_block_changelog(),
    wikiIndex: () => m.ste_block_wikiIndex(),
    blogList: () => m.ste_block_blogList(),
    search: () => m.ste_block_search(),
    pulse: () => m.ste_block_pulse(),
    members: () => m.ste_block_members(),
    join: () => m.ste_block_join(),
    voice: () => m.ste_block_voice(),
    channelFeed: () => m.ste_block_channelFeed(),
  };
  return labels[key]();
}
export function moduleDescription(key) {
  const descriptions = {
    staff: () => m.ste_block_staff_desc(),
    rules: () => m.ste_block_rules_desc(),
    news: () => m.ste_block_news_desc(),
    partners: () => m.ste_block_partners_desc(),
    serverStats: () => m.ste_block_serverStats_desc(),
    keyStats: () => m.ste_block_keyStats_desc(),
    appeal: () => m.ste_block_appeal_desc(),
    recruitment: () => m.ste_block_recruitment_desc(),
    form: () => m.ste_block_form_desc(),
    ticket: () => m.ste_block_ticket_desc(),
    suggestions: () => m.ste_block_suggestions_desc(),
    leaderboard: () => m.ste_block_leaderboard_desc(),
    clans: () => m.ste_block_clans_desc(),
    giveaways: () => m.ste_block_giveaways_desc(),
    events: () => m.ste_block_events_desc(),
    seasons: () => m.ste_block_seasons_desc(),
    marketplace: () => m.ste_block_marketplace_desc(),
    starboard: () => m.ste_block_starboard_desc(),
    birthdays: () => m.ste_block_birthdays_desc(),
    tournament: () => m.ste_block_tournament_desc(),
    vote: () => m.ste_block_vote_desc(),
    voteLeaderboard: () => m.ste_block_voteLeaderboard_desc(),
    profile: () => m.ste_block_profile_desc(),
    memberSettings: () => m.ste_block_memberSettings_desc(),
    memberRewards: () => m.ste_block_memberRewards_desc(),
    memberInventory: () => m.ste_block_memberInventory_desc(),
    memberQuests: () => m.ste_block_memberQuests_desc(),
    memberApplications: () => m.ste_block_memberApplications_desc(),
    memberApp: () => m.ste_block_memberApp_desc(),
    changelog: () => m.ste_block_changelog_desc(),
    wikiIndex: () => m.ste_block_wikiIndex_desc(),
    blogList: () => m.ste_block_blogList_desc(),
    search: () => m.ste_block_search_desc(),
    pulse: () => m.ste_block_pulse_desc(),
    members: () => m.ste_block_members_desc(),
    join: () => m.ste_block_join_desc(),
    voice: () => m.ste_block_voice_desc(),
    channelFeed: () => m.ste_block_channelFeed_desc(),
  };
  return descriptions[key]();
}
/** The groups of the `/` menu the modules are in. */
export const CATEGORY_LABELS = {
  vitrine: () => m.ste_cat_vitrine(),
  demarches: () => m.ste_cat_demarches(),
  engagement: () => m.ste_cat_engagement(),
  membre: () => m.ste_cat_membre(),
  contenus: () => m.ste_cat_contenus(),
  discord: () => m.ste_cat_discord(),
};
export function moduleSummary(key, raw, catalog) {
  const config = normalizeModuleConfig(key, raw);
  switch (key) {
    case 'leaderboard':
      return m.ste_sum_leaderboard({ variant: leaderboardVariantLabel(String(config.variant)), limit: Number(config.limit) });
    case 'clans':
      return m.ste_sum_clans({ variant: config.variant === 'rpg' ? m.ste_variant_clans_rpg() : m.ste_variant_clans_leveling(), limit: Number(config.limit) });
    case 'news':
    case 'events':
    case 'marketplace':
    case 'voteLeaderboard':
    case 'changelog':
    case 'starboard':
    case 'birthdays':
    case 'blogList':
    case 'seasons':
      return m.ste_sum_limit({ limit: Number(config.limit) });
    case 'giveaways':
      return m.ste_sum_giveaways({ limit: Number(config.limit) });
    case 'form': {
      const form = catalog?.forms.find((f) => f.id === config.formId);
      return form ? form.name : m.ste_sum_form_missing();
    }
    case 'tournament': {
      if (!config.tournamentId)
        return m.ste_sum_tournament_latest();
      return catalog?.tournaments.find((t) => t.id === config.tournamentId)?.title ?? m.ste_sum_tournament_missing();
    }
    case 'recruitment': {
      const ids = config.formIds ?? [];
      return ids.length === 0 ? m.ste_sum_recruitment_all() : m.ste_sum_recruitment_some({ count: ids.length });
    }
    case 'staff': {
      const ids = config.hierarchyIds ?? [];
      const layout = config.layout === 'org' ? m.ste_layout_org() : m.ste_layout_grid();
      return ids.length === 0 ? m.ste_sum_staff_all({ layout }) : m.ste_sum_staff_some({ layout, count: ids.length });
    }
    case 'partners':
      return m.ste_sum_partners({ count: (config.items ?? []).length });
    case 'channelFeed': {
      const channel = catalog?.channels.find((c) => c.id === config.channelId);
      return channel ? `#${channel.name}` : m.ste_sum_channel_missing();
    }
    case 'suggestions':
      return m.ste_sum_limit({ limit: Number(config.limit) });
    case 'keyStats': {
      const items = config.items ?? [];
      return items.map((item) => item.label || keyStatLabel(item.metric)).join(' · ') || moduleDescription(key);
    }
    default:
      return moduleDescription(key);
  }
}
export function keyStatLabel(metric) {
  const labels = {
    members: () => m.ste_metric_members(),
    online: () => m.ste_metric_online(),
    boosts: () => m.ste_metric_boosts(),
    channels: () => m.ste_metric_channels(),
    messages30d: () => m.ste_metric_messages30d(),
    voiceHours30d: () => m.ste_metric_voice_hours30d(),
    joined30d: () => m.ste_metric_joined30d(),
    wikiPages: () => m.ste_metric_wiki_pages(),
    blogArticles: () => m.ste_metric_blog_articles(),
    custom: () => m.ste_metric_custom(),
  };
  return labels[metric]();
}
export function leaderboardVariantLabel(variant) {
  switch (variant) {
    case 'prestige':
      return m.ste_variant_prestige();
    case 'reputation':
      return m.ste_variant_reputation();
    case 'season':
      return m.ste_variant_season();
    case 'economy':
      return m.ste_variant_economy();
    default:
      return m.ste_variant_xp();
  }
}
