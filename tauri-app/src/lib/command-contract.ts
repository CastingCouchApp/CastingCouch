import type {AlertDefinition, UpdatePackage} from "./api";
export type FirstRunDraft = { displayName: string; channelName: string; obsHost: string; obsPort: number; startScene: string; liveScene: string; pauseScene: string; endScene: string; overlayRoot: string };

export type LegalDocument = { id: string; version: string; title: string; text: string; draft: boolean };

export type AudioBatchResult = { applied: number; failed: Array<string>; message: string };

export type NotificationItem = { timestamp: string; severity: string; message: string; isRead: boolean };

export type NotificationSnapshot = { entries: Array<NotificationItem>; total: number; unreadCount: number; warnings: Array<string>; recoveryBackup: string | null };

export type PreflightCheck = { key: string; label: string; ok: boolean; detail: string };

export type PreflightSnapshot = { checkedAt: string; warningCount: number; checks: Array<PreflightCheck> };

export type StreamEndPreferences = { mode: string; endSceneSeconds: number; raidOnStreamEnd: boolean; selectedRaidChannel: string; raidCountdownSeconds: number; raidStartTimeoutSeconds: number; stopStreamAfterRaid: boolean; stopMusicAfterRaid: boolean; plannedSeconds: number; plannedMinutes: number };

export type StreamEndSnapshot = { runId: number; active: boolean; phase: string; status: string; remainingSeconds: number; totalSeconds: number; attempt: number; targetLogin: string; targetDisplayName: string; canRaidNow: boolean; raidPending: boolean; pendingAction: string | null; broadcasterId: string; broadcasterLogin: string; error: string | null; warnings: Array<string> };

export type DashboardDraft = { cards: Array<DashboardCardDraft>; sceneButtons: Array<SceneButtonDraft>; preferences: DashboardPreferences };

export type DashboardPreferences = { showServiceStatus: boolean; showStreamControls: boolean; showLivePanels: boolean; showQuickServices: boolean; showAdvancedTools: boolean; showNotifications: boolean; showStreamHistory: boolean; autoFocusModeOnStreamStart: boolean; autoExitFocusModeOnStreamEnd: boolean; obsScenePreviewSize: string; dashboardStatistic: string; streamEndExpanded: boolean };

export type DashboardCardDraft = { key: string; visible: boolean; zone: string; size: string };

export type SceneButtonDraft = { id: string; title: string; sceneName: string; iconKind: string; iconValue: string; color: string };

export type GoalDraft = { title: string; current: string; target: string; fontFace: string; fontSize: string; currency: string; reason: string };

export type GoalsDraft = { overlayScene: string; follower: GoalDraft; subscriptions: GoalDraft; donation: GoalDraft };

export type RaidSuggestion = { login: string; displayName: string; isLive: boolean; sourceLabel: string };

export type RaidSuggestions = { suggestions: Array<RaidSuggestion>; warnings: Array<string> };

export type RaidTarget = { id: string; login: string; displayName: string; profileImageUrl: string; channelUrl: string; isOnline: boolean; category: string; title: string; viewerCount: number; startedAt: string | null };

export type RaidStarted = { target: RaidTarget; response: unknown; warnings: Array<string> };

export type RaidState = { requestedTarget: string | null; requestedAt: string | null; lastError: string | null };

export type ObsControl =
  | { action: "start_stream" }
  | { action: "stop_stream" }
  | { action: "start_record" }
  | { action: "stop_record" }
  | { action: "pause_record" }
  | { action: "resume_record" }
  | { action: "start_replay_buffer" }
  | { action: "stop_replay_buffer" }
  | { action: "save_replay_buffer" }
  | { action: "start_virtual_cam" }
  | { action: "stop_virtual_cam" }
  | { action: "set_profile"; profileName: string }
  | { action: "set_scene_collection"; sceneCollectionName: string }
  | { action: "set_transition"; transitionName: string }
  | { action: "set_transition_duration"; transitionDuration: number }
  | { action: "set_mute"; inputName: string; inputMuted: boolean }
  | { action: "set_volume"; inputName: string; inputVolumeDb: number }
  | { action: "set_monitor"; inputName: string; monitorType: string }
  | { action: "set_sync_offset"; inputName: string; inputAudioSyncOffset: number }
  | { action: "set_visibility"; sceneName: string; sceneItemId: number; sceneItemEnabled: boolean }
  | { action: "set_locked"; sceneName: string; sceneItemId: number; sceneItemLocked: boolean }
  | { action: "set_index"; sceneName: string; sceneItemId: number; sceneItemIndex: number }
  | { action: "set_transform"; sceneName: string; sceneItemId: number; sceneItemTransform: unknown }
  | { action: "set_filter"; sourceName: string; filterName: string; filterEnabled: boolean }
  | { action: "set_input_settings"; inputName: string; inputSettings: unknown }
  | { action: "restart_media"; inputName: string }
  | { action: "stop_media"; inputName: string }
  | { action: "refresh_browser"; inputName: string };

export type ObsQuery =
  | { query: "transform"; sceneName: string; sceneItemId: number }
  | { query: "profiles" }
  | { query: "scene_collections" }
  | { query: "transitions" }
  | { query: "current_transition" }
  | { query: "inputs" }
  | { query: "input_catalog" }
  | { query: "scene_items"; sceneName: string }
  | { query: "group_items"; sceneName: string }
  | { query: "input_settings"; inputName: string }
  | { query: "mute"; inputName: string }
  | { query: "volume"; inputName: string }
  | { query: "audio_monitor"; inputName: string }
  | { query: "audio_sync_offset"; inputName: string }
  | { query: "filters"; sourceName: string }
  | { query: "filter_settings"; sourceName: string; filterName: string };

export type ObsAudioAction =
  | { action: "mute_all"; muted: boolean }
  | { action: "solo_category"; category: string }
  | { action: "mute_category"; category: string; muted: boolean }
  | { action: "set_category_volume"; category: string; volumeDb: number };

export type SpotifyAction =
  | { action: "play" }
  | { action: "pause" }
  | { action: "next" }
  | { action: "previous" }
  | { action: "volume"; percent: number }
  | { action: "seek"; positionMs: number }
  | { action: "shuffle"; enabled: boolean }
  | { action: "repeat"; mode: string }
  | { action: "transfer"; deviceId: string }
  | { action: "play_track"; uri: string }
  | { action: "play_playlist"; uri: string }
  | { action: "restore_playback"; contextUri: string; trackUri?: string | null }
  | { action: "queue"; uri: string }
  | { action: "save_track"; id: string }
  | { action: "remove_saved_track"; id: string };

export type SpotifyQuery =
  | { query: "playback" }
  | { query: "devices" }
  | { query: "queue" }
  | { query: "recent" }
  | { query: "saved" }
  | { query: "playlists" }
  | { query: "all_playlists" }
  | { query: "saved_status"; ids: Array<string> }
  | { query: "playlist_tracks"; id: string }
  | { query: "search"; text: string };

export type MusicAction =
  | { action: "scene"; scene: string; force: boolean }
  | { action: "stream_started" }
  | { action: "stream_stopped" }
  | { action: "start_playlist" }
  | { action: "fade_in" }
  | { action: "fade_out" }
  | { action: "fade_to"; percent: number; milliseconds: number; pauseAtEnd: boolean }
  | { action: "stop" }
  | { action: "restore_state"; state: unknown; fadeSeconds: number };

export type MusicPlayerAction =
  | { action: "play" }
  | { action: "pause" }
  | { action: "play_pause" }
  | { action: "next" }
  | { action: "previous" }
  | { action: "seek"; positionMs: number }
  | { action: "volume"; percent: number };

export type MusicStateAction =
  | { action: "capture"; group: string }
  | { action: "restore"; group: string; fadeSeconds: number }
  | { action: "discard"; group: string }
  | { action: "discard_all" }
  | { action: "cleanup" }
  | { action: "history_edit"; entries: Array<string>; favorite?: boolean | null; note?: string | null; remove: boolean }
  | { action: "history_clear" }
  | { action: "history_filters"; filters: unknown }
  | { action: "backup" }
  | { action: "backup_preview"; id: string }
  | { action: "backup_restore"; id: string; options: unknown; original: unknown }
  | { action: "backup_delete"; id: string }
  | { action: "history_import"; path: string }
  | { action: "history_export"; path: string; entries?: Array<string> | null; csv: boolean }
  | { action: "profile_save"; profile: unknown }
  | { action: "profile_delete"; name: string }
  | { action: "profiles_preview"; path: string }
  | { action: "profiles_import"; proposals: unknown; actions: Array<string>; original: unknown }
  | { action: "profiles_export"; path: string };

export type TwitchAction =
  | { action: "channel"; title: string; categoryId: string }
  | { action: "send_chat"; message: string }
  | { action: "ban"; id: string; duration?: number | null; reason: string }
  | { action: "unban"; id: string }
  | { action: "delete_chat"; messageId?: string | null }
  | { action: "raid"; id: string }
  | { action: "cancel_raid" }
  | { action: "create_reward"; title: string; cost: number; prompt: string; isEnabled?: boolean | null; isUserInputRequired?: boolean | null; backgroundColor?: string | null }
  | { action: "update_reward"; id: string; title?: string | null; cost?: number | null; prompt?: string | null; isEnabled?: boolean | null; isPaused?: boolean | null; isUserInputRequired?: boolean | null; backgroundColor?: string | null }
  | { action: "delete_reward"; id: string }
  | { action: "update_redemption"; rewardId: string; id: string; status: string }
  | { action: "create_poll"; title: string; choices: Array<string>; duration: number }
  | { action: "end_poll"; id: string; status: string }
  | { action: "create_prediction"; title: string; outcomes: Array<string>; window: number }
  | { action: "end_prediction"; id: string; status: string; winningOutcomeId?: string | null };

export type ModerationAction =
  | { action: "timeout"; user: string; byId: boolean; minutes: number; reason: string }
  | { action: "ban"; user: string; byId: boolean; reason: string }
  | { action: "unban"; user: string; byId: boolean }
  | { action: "delete_message"; messageId: string }
  | { action: "clear_chat" };

export type TwitchQuery =
  | { query: "channel" }
  | { query: "stream" }
  | { query: "followers" }
  | { query: "subscriptions" }
  | { query: "chatters" }
  | { query: "followed_channels" }
  | { query: "followed_streams" }
  | { query: "rewards" }
  | { query: "polls" }
  | { query: "predictions" }
  | { query: "search_categories"; text: string }
  | { query: "search_channels"; text: string }
  | { query: "redemptions"; rewardId: string; status?: string | null };
// Generated from src-tauri/src/lib.rs. Run npm run contracts:generate.
export type CommandInvocation =
  | [command: "launch_service", args: { service: string }]
  | [command: "stream_end_snapshot", args?: Record<string, never>]
  | [command: "stream_end_status", args?: Record<string, never>]
  | [command: "save_stream_end_preferences", args: { original: unknown; draft: StreamEndPreferences }]
  | [command: "start_stream_end", args: { planned: boolean; seconds?: number | null; reviewed?: unknown | null }]
  | [command: "stream_end_control", args: { action: string }]
  | [command: "dashboard_snapshot", args?: Record<string, never>]
  | [command: "save_dashboard", args: { original: unknown; draft: DashboardDraft }]
  | [command: "dashboard_image_preview", args: { path: string }]
  | [command: "dashboard_asset_choices", args?: Record<string, never>]
  | [command: "dashboard_obs_preview", args?: Record<string, never>]
  | [command: "list_extension_packs", args?: Record<string, never>]
  | [command: "import_extension_pack", args: { path: string }]
  | [command: "uninstall_extension_pack", args: { id: string }]
  | [command: "list_profiles", args?: Record<string, never>]
  | [command: "create_profile", args: { name: string; description: string }]
  | [command: "update_profile", args: { id: string; name: string; description: string }]
  | [command: "import_profile", args: { path: string }]
  | [command: "export_profile", args: { id: string; path: string }]
  | [command: "delete_profile", args: { id: string }]
  | [command: "apply_profile", args: { id: string; original: unknown }]
  | [command: "open_twitch_chat", args?: Record<string, never>]
  | [command: "twitch_moderate", args: { action: ModerationAction }]
  | [command: "twitch_moderation_snapshot", args?: Record<string, never>]
  | [command: "clear_twitch_moderation_view", args?: Record<string, never>]
  | [command: "export_twitch_moderation_log", args: { path: string }]
  | [command: "twitch_action", args: { action: TwitchAction }]
  | [command: "twitch_query", args: { query: TwitchQuery; after?: string | null }]
  | [command: "twitch_metrics_snapshot", args?: Record<string, never>]
  | [command: "stream_history_snapshot", args?: { sessionId?: string | null }]
  | [command: "notifications_snapshot", args: { filter: string }]
  | [command: "notifications_mark_read", args?: Record<string, never>]
  | [command: "notifications_clear", args?: Record<string, never>]
  | [command: "notifications_retry", args?: Record<string, never>]
  | [command: "creator_intelligence_snapshot", args: { lookbackDays: number }]
  | [command: "record_creator_note", args: { note: string; requestId: string }]
  | [command: "complete_creator_action", args: { actionId: string }]
  | [command: "start_creator_experiment", args: { actionId: string }]
  | [command: "generate_creator_weekly_report", args?: Record<string, never>]
  | [command: "open_creator_intelligence_folder", args?: Record<string, never>]
  | [command: "retry_stream_history", args?: Record<string, never>]
  | [command: "latest_stream_summary", args?: Record<string, never>]
  | [command: "export_stream_history", args: { format: string; path: string }]
  | [command: "open_stream_history_folder", args?: Record<string, never>]
  | [command: "twitch_raid_settings", args?: Record<string, never>]
  | [command: "save_twitch_raid_settings", args: { channels: Array<string>; selected: string; original: unknown }]
  | [command: "select_twitch_raid_target", args: { login: string }]
  | [command: "twitch_raid_suggestions", args: { query: string; force?: boolean | null }]
  | [command: "twitch_raid_target", args: { login: string }]
  | [command: "twitch_raid_state", args?: Record<string, never>]
  | [command: "start_twitch_raid", args: { login: string }]
  | [command: "cancel_twitch_raid", args?: Record<string, never>]
  | [command: "acknowledge_twitch_raid", args?: Record<string, never>]
  | [command: "refresh_twitch_metrics", args?: Record<string, never>]
  | [command: "twitch_goals_snapshot", args?: Record<string, never>]
  | [command: "save_twitch_goals", args: { draft: GoalsDraft; original: unknown }]
  | [command: "twitch_event_feed", args?: Record<string, never>]
  | [command: "twitch_chat_feed", args?: Record<string, never>]
  | [command: "chat_history", args?: Record<string, never>]
  | [command: "chat_catalog_status", args?: Record<string, never>]
  | [command: "refresh_chat_catalogs", args?: Record<string, never>]
  | [command: "countdown_status", args?: Record<string, never>]
  | [command: "set_countdown", args: { seconds: number; label: string }]
  | [command: "spotify_action", args: { action: SpotifyAction }]
  | [command: "music_automation_action", args: { action: MusicAction }]
  | [command: "music_automation_status", args?: Record<string, never>]
  | [command: "music_state_action", args: { action: MusicStateAction }]
  | [command: "music_state_snapshot", args?: Record<string, never>]
  | [command: "music_statistics_snapshot", args?: Record<string, never>]
  | [command: "reset_music_statistics", args?: Record<string, never>]
  | [command: "open_music_state_folder", args: { backups: boolean }]
  | [command: "set_spotify_playlist_favorite", args: { uri: string; favorite: boolean }]
  | [command: "activate_spotify_device", args: { play: boolean }]
  | [command: "spotify_query", args: { query: SpotifyQuery; offset?: number | null }]
  | [command: "setup_overlay_source", args: { canvasId: string; sceneName: string; inputName: string }]
  | [command: "obs_query", args: { query: ObsQuery }]
  | [command: "obs_control", args: { control: ObsControl }]
  | [command: "obs_audio", args: { action: ObsAudioAction }]
  | [command: "obs_audio_profiles", args?: Record<string, never>]
  | [command: "save_obs_audio_profile", args: { name: string }]
  | [command: "apply_obs_audio_profile", args: { name: string }]
  | [command: "delete_obs_audio_profile", args: { name: string }]
  | [command: "obs_output_status", args?: Record<string, never>]
  | [command: "ytm_connect", args?: Record<string, never>]
  | [command: "ytm_disconnect", args?: Record<string, never>]
  | [command: "music_player_snapshot", args?: Record<string, never>]
  | [command: "music_player_action", args: { action: MusicPlayerAction }]
  | [command: "music_overlay_snapshot", args?: Record<string, never>]
  | [command: "music_player_disconnect", args?: Record<string, never>]
  | [command: "music_player_connect", args?: Record<string, never>]
  | [command: "ytm_runtime_status", args?: Record<string, never>]
  | [command: "ytm_now_playing", args?: Record<string, never>]
  | [command: "ytm_command", args: { command: string }]
  | [command: "get_settings", args?: Record<string, never>]
  | [command: "save_settings", args: { settings: unknown; original: unknown; obsPassword?: string | null }]
  | [command: "list_canvases", args?: Record<string, never>]
  | [command: "create_canvas", args: { name: string }]
  | [command: "delete_canvas", args: { id: string }]
  | [command: "duplicate_canvas", args: { id: string }]
  | [command: "update_canvas", args: { id: string; name?: string | null; selected?: boolean | null }]
  | [command: "open_overlay_editor", args: { id: string; name: string; editorUrl: string }]
  | [command: "service_statuses", args?: Record<string, never>]
  | [command: "dashboard_preflight", args?: Record<string, never>]
  | [command: "connect_obs", args?: Record<string, never>]
  | [command: "disconnect_obs", args?: Record<string, never>]
  | [command: "obs_scenes", args?: Record<string, never>]
  | [command: "obs_set_scene", args: { scene: string }]
  | [command: "obs_current_scene", args?: Record<string, never>]
  | [command: "set_obs_password", args: { password: string }]
  | [command: "obs_has_password", args?: Record<string, never>]
  | [command: "twitch_login", args?: Record<string, never>]
  | [command: "twitch_logout", args?: Record<string, never>]
  | [command: "spotify_login", args?: Record<string, never>]
  | [command: "spotify_logout", args?: Record<string, never>]
  | [command: "alert_install_sources", args: { alertType: string }]
  | [command: "alert_stop", args?: Record<string, never>]
  | [command: "alert_clear_queue", args?: Record<string, never>]
  | [command: "list_alerts", args?: Record<string, never>]
  | [command: "upsert_alert", args: { alert: AlertDefinition; originalType?: string | null }]
  | [command: "alert_preview", args: { alert: AlertDefinition; user: string }]
  | [command: "alert_queue_settings", args: { capacity: number; delayMilliseconds: number }]
  | [command: "delete_alert", args: { alertType: string }]
  | [command: "alert_runtime", args?: { enabled?: boolean | null; obsSceneName?: string | null }]
  | [command: "test_alert", args: { alertType: string; user?: string | null }]
  | [command: "now_playing", args?: Record<string, never>]
  | [command: "app_paths", args?: Record<string, never>]
  | [command: "overlay_health_url", args?: Record<string, never>]
  | [command: "app_version", args?: Record<string, never>]
  | [command: "check_updates", args?: Record<string, never>]
  | [command: "download_update", args: { package: UpdatePackage }]
  | [command: "apply_update", args?: Record<string, never>]
  | [command: "list_backups", args?: Record<string, never>]
  | [command: "create_backup", args?: Record<string, never>]
  | [command: "preview_backup", args: { id: string }]
  | [command: "restore_backup", args: { id: string }]
  | [command: "detect_legacy_installations", args?: Record<string, never>]
  | [command: "preview_legacy_import", args: { sourcePath: string }]
  | [command: "import_legacy", args: { sourcePath: string }]
  | [command: "diagnostics_snapshot", args?: Record<string, never>]
  | [command: "diagnostics_logs", args?: { max?: number | null }]
  | [command: "export_logs", args: { path: string }]
  | [command: "create_support_package", args: { path: string }]
  | [command: "spotify_api_inspector", args: { filter: string }]
  | [command: "open_diagnostics_folder", args: { folder: string }]
  | [command: "setup_status", args?: Record<string, never>]
  | [command: "legal_documents", args?: Record<string, never>]
  | [command: "accept_legal_documents", args: { eulaAccepted: boolean; privacyAcknowledged: boolean }]
  | [command: "complete_first_run", args: { draft: FirstRunDraft }]
  | [command: "quit_app", args?: Record<string, never>]
  | [command: "startup_error", args?: Record<string, never>]
  | [command: "overlay_runtime_status", args?: Record<string, never>];
