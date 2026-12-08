import { invoke } from "@tauri-apps/api/core";

export interface GlobalStatus {
  id: string; path: string; sources: number; contents: number;
  occurrences: number; duplicateGroups: number; additionalCopies: number;
}
export interface InventoryRun {
  id: string; sourceId: string; state: string; processed: number; bytes: number;
  excluded: number; errors: number; pending: number; startedAt: string;
  finishedAt?: string; lastError?: string;
}
export interface GlobalSource { id: string; name: string; path: string; run?: InventoryRun; area?: "personal" | "whatsapp"; takeout?:{indexed:number;matched:number;invalid:number;unmatched:number} }
export interface GlobalContent { id: number; sha256: string; bytes: number; filename: string; copies: number; family?: string; mediaState?: string; previewState?: string; decision?: Preservation }
export interface ContentLocation { id: number; sourceName: string; path: string; state: string; lastSeenAt: string }
export interface CatalogPage<T> { items: T[]; next?: number }
export interface MetadataField { key: string; label: string; value: string | number; source: string; estimated: boolean }
export interface MediaInspection {
  version: number; family: string; state: string; validationTool: string; validationDetail: string;
  metadataState: string; previewState: string; fields: MetadataField[]; tools: MetadataField[];
  warnings: string[]; inspectedAt: string; metadataReadAt?: string; occurrenceId: number;
}
export interface PreparedPreview { inspection: MediaInspection; kind?: "image" | "video"; ticket?: string; sourceName?: string; unavailableReason?: string }
export type Preservation = "preserve" | "exclude" | "pending";
export type Relation = "linked" | "separate" | "unreviewed";
export interface RelatedContent { content: GlobalContent; decision: Preservation; relation?: Relation; distance?: number; reasons: string[] }
export interface GlobalReview { revision: number; decision: Preservation; related: CatalogPage<RelatedContent>; indexed: number; eligible: number; canUndo: boolean; comparisonRelation?: Relation }
export interface ReviewChange { expectedRevision: number; contentId: number; decision?: Preservation; otherId?: number; relation?: Relation }
export interface CaptureSummary { id: number; preferred: GlobalContent; versions: number; copies: number; pending: number; preserved: number; burst?: string }
export interface BurstDetail { id: string; preferred: number; captures: CatalogPage<CaptureSummary> }
export interface CaptureDetail { revision: number; id: number; preferred: number; members: CatalogPage<GlobalContent>; burst?: BurstDetail; legacyConflicts: number }
export interface BatchPreview { revision: number; captures: number; contents: number; bytes: number; previouslyPreserved: number; previouslyExcluded: number; examples: string[] }
export type CurationReason = "all" | "copies" | "single" | "edits" | "complementary" | "resolution" | "uncertain" | "burst";
export interface CurationSuggestion {captureId:number;anchor:GlobalContent;reason:Exclude<CurationReason,"all">;explanation:string[];cautions:string[];versions:number;copies:number;alreadyExcluded:number;effects:Array<{content:GlobalContent;decision:Preservation}>;cover?:number;requiresVisualConfirmation:boolean;signature:string;nextStep?:string;replacement?:GlobalContent}
export interface CurationPage {revision:number;items:CurationSuggestion[];next?:number;scanned:number}
export interface CurationPreview {revision:number;items:CurationSuggestion[];preserve:number;retire:number;preserveBytes:number;signature:string}
export interface OrganizationChange { expectedRevision: number; contentId: number; action: "cover" | "split" | "burst" | "burst_cover" | "dissolve_burst"; captureIds: number[] }
export interface ArchiveVolume { id: string; name: string; path: string; connected: boolean; available?: number }
export interface ArchivePlan { id: string; sourceId?: string; state: string; phase: string; createdAt: string; lastError?: string; items: number; bytes: number; newBytes: number; verified: number; failed: number; blocked: number; pendingDecisions: number; excluded: number; destinations: Array<{name: string; period?: string; items: number; bytes: number}> }
export interface ArchivePlanItem { id: number; content: GlobalContent; destination?: string; volumeName?: string; state: string; warning?: string; lastError?: string }
export interface LibraryTag { id: number; parentId?: number; name: string }
export interface LibraryAlbum { id: string; name: string; smart: boolean }
export interface LibraryOptions { revision: number; tags: LibraryTag[]; albums: LibraryAlbum[]; devices: Array<{model: string; displayName: string; source?: string}> }
export interface GeoBounds {south:number; north:number; west:number; east:number}
export interface LibraryGeography {located:number; unlocated:number; clusters:Array<{latitude:number;longitude:number;captures:number;label:string;bounds:GeoBounds}>; periods:Array<{month:string;captures:number;places?:string}>}
export interface LibraryFilter { text: string; from?: string; through?: string; tagId?: number; favorites: boolean; hasGps: boolean; camera?: string; sourceId?: string; bounds?:GeoBounds }
export interface GlobalLibraryItem { archivedVersions?: number; pendingVersions?: number; captureId: number; preferred: GlobalContent; versions: number; favorite: boolean; tags: number[]; burst?: string; captured?: string; camera?: string; latitude?: number; longitude?: number }
export interface GlobalLibraryDetail { revision: number; canUndo: boolean; item: GlobalLibraryItem; versions: GlobalContent[]; albums: string[] }
export interface VersionAssociation<T> {id:T;inherited:boolean;exception?:boolean;effective:boolean}
export interface VersionOrganizationState {revision:number;contentId:number;captureId:number;tags:VersionAssociation<number>[];albums:VersionAssociation<string>[]}
export interface BurstEvidence {revision:number;status:"suggested"|"rejected"|"uncertain";reasons:string[];cautions:string[];captureIds:number[];canGroup:boolean}
export interface LibraryEdit { expectedRevision: number; captureIds: number[]; action: "favorite" | "unfavorite" | "add_tag" | "remove_tag" | "add_album" | "remove_album"; tagId?: number; albumId?: string }
export interface CatalogBackup { id: string; createdAt: string; bytes: number; path: string }
export interface CatalogBackupVerification { catalogId: string; contents: number; captures: number; decisions: number; schema: number }
export interface CatalogRestore {id:string;createdAt:string;backupDate:string;contents:number;captures:number;decisions:number;pendingRestart:boolean;rollback?:string;warning?:string}
export interface CatalogMetadataState {revision:number;overrides:Array<{field:string;value:unknown;updatedAt:string}>;history:Array<{id:number;field:string;before?:unknown;after?:unknown;createdAt:string}>}
export interface MetadataMergeProposal {revision:number;target:GlobalContent;donor:GlobalContent;signature:string;manualFields:string[];fields:Array<{key:string;label:string;current?:unknown;value:unknown;sources:MetadataField[];conflict:boolean;suggested:boolean}>}
export interface SourceDiscovery {id:string;root:string;state:string;createdAt:string;folders:number;pending:number;media:number;bytes:number;skipped:number;errors:number;lastError?:string}
export interface DiscoveredFolder {id:number;path:string;name:string;media:number;bytes:number;state:string;lastError?:string}
export interface DriveRun {id: string; state: string; phase: string; createdAt: string; items: number; bytes: number; verified: number; failed: number; acknowledged: number; lastError?: string}
export interface DriveRunItem {id: number; content: GlobalContent; state: string; destination?: string; acknowledged: number; lastError?: string}
export interface DriveSetup { appConfigured: boolean; accountAuthorized: boolean; authState?: string; lastError?: string; account?: { name: string; total?: number; used?: number; available?: number; checkedAt: string } }
export interface RecoveryFilter {sourceId?: string; from?: string; through?: string; contentIds?: number[]}
export interface RecoveryCandidate {content: GlobalContent; remotePath: string; captured?: string}
export interface RecoveryRun {id: string; state: string; phase: string; createdAt: string; destination: string; filter: RecoveryFilter; sourceName?: string; items: number; bytes: number; verified: number; reused: number; failed: number; conflicts: number; received: number; lastError?: string}
export interface RecoveryItem {id: number; content: GlobalContent; state: string; destination: string; received: number; conflict: boolean; lastError?: string}
export interface AdoptionRun {id:string;destination:string;name:string;state:string;items:number;bytes:number;checked:number;failed:number;replacing:number;skipped:number;current:boolean;lastError?:string}
export interface AdoptionItem {id:number;filename:string;destination:string;previous?:string;state:string;lastError?:string}
export interface VersionProposal {visual?:{classification:string;label:string;detail:string;colorDifference:number;structureDifference:number;limited:boolean};revision:number;preferred?:number;previous?:number;canReplace:boolean;reasons:string[];cautions:string[];attributes:Array<{key:string;label:string;left?:unknown;right?:unknown;leftEstimated:boolean;rightEstimated:boolean}>}
export interface DesktopStatus {trayAvailable: boolean; working: boolean; exiting: boolean; hidden: boolean; sleepPrevented: boolean}
export interface MaintenanceSettings {enabled:boolean;intervalDays:number;remote:boolean;notifications:boolean}
export interface IntegrityRun {id:string;state:string;remote:boolean;automatic:boolean;createdAt:string;finishedAt?:string;items:number;verified:number;unavailable:number;remoteVerified:number;remotePending:number;lastError?:string}
export interface MaintenanceStatus {settings:MaintenanceSettings;nextAttempt?:string;lastNotificationError?:string;runs:IntegrityRun[]}
export interface IntegrityItem {id:number;content:GlobalContent;physical:string;remote:string;checkedAt?:string;lastError?:string}
export interface TaskNoticeFeed {unread:number;page:CatalogPage<{id:number;kind:string;state:string;createdAt:string;readAt?:string}>}
export interface CleanupReport {id:string; sourceId:string; sourceName:string; scope:string; state:string; createdAt:string; checkedAt?:string; inventoryId?:string; inventoryState?:string; files:number; processed:number; eligible:number; retiredEligible?:number; verified:number; physicalPending:number; cloudPending:number; decisionPending:number; notIncluded:number; changed:number; unknown:number; other:number; errors:number; missing:number; eligibleBytes:number; stale:boolean; lastError?:string}
export interface CleanupEntry {replacementSha256?:string;replacementFilename?:string;approvalId?:number;id:number; filename:string; path:string; state:string; bytes:number; sha256?:string; primaryPath?:string; remoteId?:string; remoteVersion?:string; checkedAt?:string; lastError?:string}
export interface ReviewEvent { id: number; kind: string; contentId: number; otherId?: number; oldValue?: string; newValue?: string; createdAt: string; contentName: string; otherName?: string }
export interface VideoJob {id:string;leftId?:number;rightId?:number;sourceId?:string;state:string;createdAt:string;items:number;completed:number;failed:number;samples:number;lastError?:string}
export interface VideoReport {classification:string;label:string;sampled:boolean;reasons:string[];cautions:string[];leftDuration:number;rightDuration:number;observations:Array<{leftAt:number;rightAt:number;frameDistance:number;colorDifference:number;visual:string;audio:string}>}
export interface BackupSettings {enabled:boolean;intervalHours:number;retentionCount:number;remote:boolean}
export interface BackupServiceStatus {settings:BackupSettings;accountId?:string;nextAttempt?:string;retentionWarning?:string;runs:Array<{id:string;state:string;automatic:boolean;accountId?:string;createdAt:string;path?:string;snapshotId?:string;lastError?:string;deletedAt?:string;files:number;verified:number;bytes:number;acknowledged:number}>}
export const globalMediaUrl = (kind: "thumbnail" | "preview" | "video", key: string | number) => `http://lumina-global.localhost/${kind}/${encodeURIComponent(key)}`;

// There is no fictitious fallback for an inventory. The browser can show the
// welcome screen; reading/creating a catalog requires the desktop application.
const desktop = <T,>(command: string, args?: Record<string, unknown>) => "__TAURI_INTERNALS__" in window
  ? invoke<T>(command, args) : Promise.reject<T>(new Error("Esta operação requer o aplicativo desktop do Lumina."));
export const globalApi = {
  versionOrganization:(contentId:number)=>desktop<VersionOrganizationState>("global_version_organization",{contentId}),
  editVersionOrganization:(change:{expectedRevision:number;contentId:number;kind:"tag"|"album";tagId?:number;albumId?:string;mode:"include"|"exclude"|"inherit"})=>desktop<number>("edit_global_version_organization",{change}),
  burstEvidence:(left:number,right:number)=>desktop<BurstEvidence>("global_burst_evidence",{left,right}),
  dismissBurst:(left:number,right:number,expectedRevision:number,rejected:boolean)=>desktop<number>("dismiss_global_burst_suggestion",{left,right,expectedRevision,rejected}),
  metadataMergeProposal: (target:number,donor:number) => desktop<MetadataMergeProposal>("global_metadata_merge_proposal",{target,donor}),
  mergeMetadata: (change:{expectedRevision:number;target:number;donor:number;fields:string[];signature:string}) => desktop<number>("merge_global_metadata",{change}),
  undoMetadataMerge: (target:number,expectedRevision:number) => desktop<number>("undo_global_metadata_merge",{target,expectedRevision}),
  curationQueue: (sourceId:string|undefined,after:number,reason:CurationReason) => desktop<CurationPage>("global_curation_queue",{sourceId,after,reason}),
  curationPreview: (sourceId:string|undefined,captureIds:number[]) => desktop<CurationPreview>("preview_global_curation",{sourceId,captureIds}),
  approveCuration: (approval:{expectedRevision:number;sourceId?:string;captureIds:number[];signature:string;visuallyConfirmed:boolean}) => desktop<number>("approve_global_curation",{approval}),
  maintenanceStatus: () => desktop<MaintenanceStatus>("global_maintenance_status"),
  setMaintenance: (settings:MaintenanceSettings) => desktop<void>("set_global_maintenance",{settings}),
  startIntegrity: (remote:boolean) => desktop<string>("start_global_integrity",{remote}),
  resumeIntegrity: (id:string) => desktop<void>("resume_global_integrity",{id}),
  integrityItems: (id:string,after:number) => desktop<CatalogPage<IntegrityItem>>("global_integrity_items",{id,after}),
  taskNotices: (before:number) => desktop<TaskNoticeFeed>("global_task_notices",{before}),
  readTaskNotices: (through:number) => desktop<void>("read_global_task_notices",{through}),
  recoveredArchives: () => desktop<Array<{id:string;destination:string;createdAt:string;items:number}>>("global_recovered_archives"),
  versionProposal: (left:number,right:number) => desktop<VersionProposal>("global_version_proposal",{left,right}),
  replaceVersion: (expectedRevision:number,previous:number,preferred:number,confirmed:boolean) => desktop<number>("replace_global_version",{expectedRevision,previous,preferred,confirmed}),
  prepareAdoption: (recovery:string,name:string) => desktop<string>("prepare_global_adoption",{recovery,name}),
  adoptions: (recovery:string) => desktop<AdoptionRun[]>("list_global_adoptions",{recovery}),
  adoptionItems: (id:string,after:number) => desktop<CatalogPage<AdoptionItem>>("global_adoption_items",{id,after}),
  startAdoption: (id:string,approve:boolean) => desktop<void>("start_global_adoption",{id,approve}),
  metadataState: (contentId:number) => desktop<CatalogMetadataState>("global_metadata_state",{contentId}),
  changeMetadata: (change:{expectedRevision:number;contentId:number;field:"capturedAt"|"location"|"reconciled";value:unknown|null}) => desktop<CatalogMetadataState>("change_global_metadata",{change}),
  workSettings: () => desktop<{resourceProfile:string}>("global_work_settings"),
  setWorkSettings: (resourceProfile:string) => desktop<{resourceProfile:string}>("set_global_work_settings",{settings:{resourceProfile}}),
  prepareCatalogRestore: (path:string) => desktop<CatalogRestore>("prepare_global_catalog_restore",{path}),
  approveCatalogRestore: (id:string) => desktop<CatalogRestore>("approve_global_catalog_restore",{id}),
  pendingCatalogRestore: () => desktop<CatalogRestore|null>("pending_global_catalog_restore"),
  cancelCatalogRestore: () => desktop<void>("cancel_global_catalog_restore"),
  createDiscovery: (path:string) => desktop<string>("create_global_discovery",{path}),
  resumeDiscovery: (id:string) => desktop<void>("resume_global_discovery",{id}),
  discoveries: () => desktop<SourceDiscovery[]>("list_global_discoveries"),
  discoveryFolders: (id:string,after:number) => desktop<CatalogPage<DiscoveredFolder>>("global_discovery_folders",{id,after}),
  cleanupReports: (sourceId:string) => desktop<CleanupReport[]>("list_global_cleanup_reports",{sourceId}),
  createCleanup: (sourceId:string) => desktop<string>("create_global_cleanup",{sourceId}),
  resumeCleanup: (id:string) => desktop<void>("resume_global_cleanup",{id}),
  cleanupEntries: (id:string,after:number) => desktop<CatalogPage<CleanupEntry>>("global_cleanup_entries",{id,after}),
  exportCleanup: (id:string,destination:string) => desktop<{path:string; rows:number}>("export_global_cleanup",{id,destination}),
  revealCleanupEntry: (id:string,entry:number) => desktop<void>("reveal_global_cleanup_entry",{id,entry}),
  desktopStatus: () => "__TAURI_INTERNALS__" in window ? desktop<DesktopStatus>("desktop_status") : Promise.resolve(null),
  hideDesktop: () => desktop<void>("hide_desktop"),
  quitDesktop: () => desktop<void>("quit_desktop"),
  status: () => "__TAURI_INTERNALS__" in window
    ? invoke<GlobalStatus | null>("global_catalog_status") : Promise.resolve(null),
  create: () => desktop<GlobalStatus>("create_global_catalog"),
  sources: () => desktop<GlobalSource[]>("list_global_sources"),
  register: (path: string, name: string) => desktop<string>("register_global_source", { path, name }),
  start: (sourceId: string, resumeId?: string) => desktop<string>("start_global_inventory", { sourceId, resumeId: resumeId ?? null }),
  pause: (id: string) => desktop<void>("pause_global_inventory", { id }),
  contents: (sourceId: string | undefined, after: number, duplicatesOnly: boolean) =>
    desktop<CatalogPage<GlobalContent>>("list_global_contents", { sourceId: sourceId ?? null, after, duplicatesOnly }),
  locations: (contentId: number, after: number) =>
    desktop<CatalogPage<ContentLocation>>("global_content_locations", { contentId, after }),
  prepare: (contentId: number) => desktop<PreparedPreview>("prepare_global_preview", { contentId }),
  release: (ticket: string) => desktop<void>("release_global_preview", { ticket }),
  review: (contentId: number, after = 0, otherId?: number) => desktop<GlobalReview>("global_review", { contentId, after, otherId: otherId ?? null }),
  changeReview: (change: ReviewChange) => desktop<number>("change_global_review", { change }),
  undoReview: (contentId: number, expectedRevision: number) => desktop<number>("undo_global_review", { contentId, expectedRevision }),
  indexReview: (after: number) => desktop<{ processed: number; skipped: number; next?: number }>("index_global_review", { after }),
  reviewHistory: (contentId: number, before = 0) => desktop<CatalogPage<ReviewEvent>>("global_review_history", { contentId, before }),
  captures: (sourceId: string | undefined, after: number, lane: string) => desktop<CatalogPage<CaptureSummary>>("list_global_captures", { sourceId: sourceId ?? null, after, lane }),
  capture: (contentId: number, after = 0, burstAfter = 0) => desktop<CaptureDetail>("global_capture", { contentId, after, burstAfter }),
  batchPreview: (captureIds: number[]) => desktop<BatchPreview>("preview_global_batch", { captureIds }),
  batchChange: (expectedRevision: number, captureIds: number[], decision: Preservation) => desktop<number>("change_global_batch", { change: { expectedRevision, captureIds, decision } }),
  organize: (change: OrganizationChange) => desktop<number>("organize_global_capture", { change }),
  archiveVolumes: () => desktop<ArchiveVolume[]>("global_archive_volumes"),
  registerArchive: (path: string, name: string) => desktop<string>("register_global_archive", { path, name }),
  sourceArea: (sourceId: string, area: string) => desktop<void>("set_global_source_area", { sourceId, area }),
  createPlan: (sourceId?: string) => desktop<string>("create_global_plan", { sourceId: sourceId ?? null }),
  plans: (sourceId?: string) => desktop<ArchivePlan[]>("list_global_plans", { sourceId: sourceId ?? null }),
  planItems: (planId: string, after: number) => desktop<CatalogPage<ArchivePlanItem>>("global_plan_items", { planId, after }),
  startPlan: (id: string, approve: boolean) => desktop<void>("start_global_plan", { id, approve }),
  libraryOptions: () => desktop<LibraryOptions>("global_library_options"),
  libraryGeography: (bounds:GeoBounds,sourceId?:string)=>desktop<LibraryGeography>("global_library_geography",{bounds,sourceId:sourceId??null}),
  library: (after: number, filter: LibraryFilter, albumId?: string) => desktop<CatalogPage<GlobalLibraryItem>>("list_global_library", { request: { after, filter, albumId: albumId ?? null } }),
  knownLibrary: (after: number, filter: LibraryFilter, albumId?: string, scope = "all") => desktop<CatalogPage<GlobalLibraryItem>>("list_known_library", { request: { after, filter, albumId: albumId ?? null }, scope }),
  knownLibraryDetail: (captureId: number) => desktop<GlobalLibraryDetail>("known_library_detail", { captureId }),
  libraryDetail: (captureId: number) => desktop<GlobalLibraryDetail>("global_library_detail", { captureId }),
  saveTag: (name: string, parentId?: number, id?: number) => desktop<number>("save_global_tag", { name, parentId: parentId ?? null, id: id ?? null }),
  saveAlbum: (name: string, rules?: LibraryFilter) => desktop<string>("save_global_album", { name, rules: rules ?? null }),
  deviceAlias: (model: string, name: string) => desktop<void>("set_global_device_alias", { model, name }),
  libraryEdit: (change: LibraryEdit) => desktop<number>("edit_global_library", { change }),
  videoJobs: () => desktop<VideoJob[]>("global_video_jobs"),
  videoReport: (left:number,right:number) => desktop<VideoReport|null>("global_video_report",{left,right}),
  compareVideos: (left:number,right:number) => desktop<string>("start_global_video_comparison",{left,right}),
  indexVideos: (sourceId?:string) => desktop<string>("start_global_video_index",{sourceId:sourceId??null}),
  resumeVideos: (id:string) => desktop<void>("resume_global_video_analysis",{id}),
  backupServiceStatus: () => desktop<BackupServiceStatus>("global_catalog_backup_status"),
  setBackupSettings: (settings:BackupSettings) => desktop<void>("set_global_catalog_backup_settings",{settings}),
  startScheduledBackup: () => desktop<string>("start_global_catalog_backup"),
  resumeScheduledBackup: (id:string) => desktop<void>("resume_global_catalog_backup",{id}),
  abandonScheduledBackup: (id:string) => desktop<void>("abandon_global_catalog_backup",{id}),
  catalogBackups: () => desktop<CatalogBackup[]>("list_global_catalog_backups"),
  createCatalogBackup: (destination?: string) => desktop<CatalogBackup>("create_global_catalog_backup", { destination: destination ?? null }),
  verifyCatalogBackup: (path: string) => desktop<CatalogBackupVerification>("verify_global_catalog_backup", { path }),
  driveSetup: () => desktop<DriveSetup>("global_drive_setup"),
  importDriveClient: (path: string) => desktop<DriveSetup>("import_global_drive_client", { path }),
  connectDrive: () => desktop<void>("connect_global_drive"),
  cancelDriveLogin: () => desktop<void>("cancel_global_drive_login"),
  refreshDriveAccount: () => desktop<DriveSetup>("refresh_global_drive_account"),
  disconnectDrive: () => desktop<DriveSetup>("disconnect_global_drive"),
  driveRuns: () => desktop<DriveRun[]>("list_global_drive_runs"),
  driveRunItems: (id: string, after: number) => desktop<CatalogPage<DriveRunItem>>("global_drive_run_items",{id,after}),
  createDriveRun: (sourceId?: string) => desktop<string>("create_global_drive_run",{sourceId:sourceId??null}),
  startDriveRun: (id: string, approve: boolean) => desktop<void>("start_global_drive_run",{id,approve}),
  recoveryCandidates: (filter: RecoveryFilter, after: number) => desktop<CatalogPage<RecoveryCandidate>>("global_recovery_candidates",{filter,after}),
  createRecovery: (destination: string, filter: RecoveryFilter) => desktop<string>("create_global_recovery",{destination,filter}),
  startRecovery: (id: string, approve: boolean) => desktop<void>("start_global_recovery",{id,approve}),
  recoveries: () => desktop<RecoveryRun[]>("list_global_recoveries"),
  recoveryItems: (id: string, after: number) => desktop<CatalogPage<RecoveryItem>>("global_recovery_items",{id,after}),
};
