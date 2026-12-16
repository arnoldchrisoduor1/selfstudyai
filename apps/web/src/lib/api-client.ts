import { logger } from "@/lib/logger";

export class ApiError extends Error {
  readonly status: number;
  readonly method: string;
  readonly path: string;
  readonly requestId: string | null;

  constructor(status: number, method: string, path: string, requestId: string | null) {
    super("api request failed");
    this.status = status;
    this.method = method;
    this.path = path;
    this.requestId = requestId;
  }
}

const BEARER_STORAGE_KEY = "study_bearer_token";

function apiBase(): string {
  if (typeof window !== "undefined") {
    const runtime = (window as Window & { __STUDY_API_BASE__?: string }).__STUDY_API_BASE__;
    if (runtime) return runtime.replace(/\/$/, "");
  }
  const configured = process.env.NEXT_PUBLIC_API_BASE_URL;
  if (configured === undefined) return "http://127.0.0.1:18080";
  return configured.replace(/\/$/, "");
}

/** Tauri sets `window.__STUDY_API_BASE__`; use bearer sessions instead of cookies. */
export function isDesktopClient(): boolean {
  if (typeof window === "undefined") return false;
  return Boolean((window as Window & { __STUDY_API_BASE__?: string }).__STUDY_API_BASE__);
}

function bearerToken(): string | null {
  if (typeof window === "undefined") return null;
  return window.localStorage.getItem(BEARER_STORAGE_KEY);
}

function setBearerToken(token: string | null) {
  if (typeof window === "undefined") return;
  if (token === null) window.localStorage.removeItem(BEARER_STORAGE_KEY);
  else window.localStorage.setItem(BEARER_STORAGE_KEY, token);
}

function clientHeaders(): Record<string, string> {
  const headers: Record<string, string> = {};
  if (isDesktopClient()) headers["x-study-client"] = "desktop";
  const token = bearerToken();
  if (token) headers.Authorization = `Bearer ${token}`;
  return headers;
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const started = performance.now();
  try {
    const response = await fetch(`${apiBase()}${path}`, {
      method,
      credentials: "include",
      headers: {
        Accept: "application/json",
        ...clientHeaders(),
        ...(body === undefined ? {} : { "Content-Type": "application/json" }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const requestId = response.headers.get("x-request-id");
    if (!response.ok) {
      logger.error("api", "api request failed", {
        method,
        path,
        status: response.status,
        requestId,
        durationMs: Math.round(performance.now() - started),
      });
      throw new ApiError(response.status, method, path, requestId);
    }
    if (response.status === 204) return undefined as T;
    return (await response.json()) as T;
  } catch (error) {
    if (error instanceof ApiError) throw error;
    logger.error("api", "api request failed", {
      method,
      path,
      status: 0,
      requestId: null,
      durationMs: Math.round(performance.now() - started),
    });
    throw new ApiError(0, method, path, null);
  }
}

export function apiGet<T>(path: string): Promise<T> {
  return request<T>("GET", path);
}

export function apiSend<T>(
  method: "POST" | "PATCH" | "DELETE" | "PUT",
  path: string,
  body?: unknown,
): Promise<T> {
  return request<T>(method, path, body);
}

export interface Subject {
  id: string;
  name: string;
  description: string | null;
  category?: string | null;
  level?: string | null;
  archived?: boolean;
  due_count?: number;
  exam_on?: string | null;
  mastery_pct?: number;
  mastery_delta?: number;
  mastered_count?: number;
  card_count?: number;
  gold_accuracy?: number | null;
  created_at: string;
  updated_at: string;
}

export interface Setting {
  id: string;
  key: string;
  value: string;
  created_at: string;
  updated_at: string;
}

export interface LocalProfile {
  id: string;
  display_name: string;
  created_at: string;
  updated_at: string;
}

export function listSubjects(): Promise<Subject[]> {
  return apiGet("/subjects");
}

export function getSubject(id: string): Promise<Subject> {
  return apiGet(`/subjects/${id}`);
}

export function createSubject(input: { name: string; description: string | null }): Promise<Subject> {
  return apiSend("POST", "/subjects", input);
}

export function updateSubject(
  id: string,
  input: { name: string; description: string | null },
): Promise<Subject> {
  return apiSend("PATCH", `/subjects/${id}`, input);
}

export function deleteSubject(id: string): Promise<void> {
  return apiSend("DELETE", `/subjects/${id}`);
}

export function listSettings(): Promise<Setting[]> {
  return apiGet("/settings");
}

export function createSetting(input: { key: string; value: string }): Promise<Setting> {
  return apiSend("POST", "/settings", input);
}

export function updateSetting(id: string, input: { key: string; value: string }): Promise<Setting> {
  return apiSend("PATCH", `/settings/${id}`, input);
}

export function listProfiles(): Promise<LocalProfile[]> {
  return apiGet("/local-profiles");
}

export function createProfile(input: { display_name: string }): Promise<LocalProfile> {
  return apiSend("POST", "/local-profiles", input);
}

export function updateProfile(id: string, input: { display_name: string }): Promise<LocalProfile> {
  return apiSend("PATCH", `/local-profiles/${id}`, input);
}

export interface Source {
  id: string;
  subject_id: string;
  title: string;
  kind: string;
  file_name: string;
  content_hash: string;
  status: string;
  error: string | null;
  progress: number;
  needs_reembed: boolean;
  bytes?: number;
  page_count?: number | null;
  author?: string | null;
  created_at: string;
  updated_at: string;
  stages?: { name: string; status: string; error: string | null; position: number }[];
}

export interface Topic {
  id: string;
  source_id: string;
  parent_id: string | null;
  title: string;
  position: number;
  is_core: boolean;
  role: string;
  include_in_study: boolean;
  created_at: string;
  updated_at: string;
}

export interface Chunk {
  id: string;
  source_id: string;
  topic_id: string;
  position: number;
  text: string;
  token_count: number;
  page_ref: string | null;
  created_at: string;
  updated_at: string;
}

export interface ChunkAnchor {
  source_id: string;
  source_title: string;
  topic_title: string;
  page_start: number | null;
  page_end: number | null;
  page_ref: string | null;
}

export function getChunkAnchor(chunkId: string): Promise<ChunkAnchor> {
  return apiGet<ChunkAnchor>(`/chunks/${encodeURIComponent(chunkId)}/anchor`);
}

export function sourcePagePath(sourceId: string, page: number): string {
  return `/sources/${encodeURIComponent(sourceId)}/pages/${page}`;
}

/** Authenticated page image as a blob object URL (revoke when done). */
export async function fetchSourcePageObjectUrl(sourceId: string, page: number): Promise<string> {
  const path = sourcePagePath(sourceId, page);
  const started = performance.now();
  const response = await fetch(`${apiBase()}${path}`, {
    method: "GET",
    credentials: "include",
    headers: { Accept: "image/png", ...clientHeaders() },
  });
  const requestId = response.headers.get("x-request-id");
  if (!response.ok) {
    logger.error("api", "api request failed", {
      method: "GET",
      path,
      status: response.status,
      requestId,
      durationMs: Math.round(performance.now() - started),
    });
    throw new ApiError(response.status, "GET", path, requestId);
  }
  const blob = await response.blob();
  return URL.createObjectURL(blob);
}

export interface SearchHit {
  chunk_id: string;
  source_id: string;
  source_title: string;
  topic_id: string;
  topic_title: string;
  page_ref: string | null;
  text: string;
  score: number;
}

export interface AiProvider {
  id: string;
  name: string;
  kind: string;
  base_url: string | null;
  has_api_key: boolean;
  api_key_hint: string | null;
  chat_model: string;
  embedding_model: string;
  embedding_dimensions: number;
  created_at: string;
  updated_at: string;
}

async function uploadRequest<T>(path: string, form: FormData): Promise<T> {
  const started = performance.now();
  try {
    const response = await fetch(`${apiBase()}${path}`, {
      method: "POST",
      credentials: "include",
      headers: { Accept: "application/json", ...clientHeaders() },
      body: form,
    });
    const requestId = response.headers.get("x-request-id");
    if (!response.ok) {
      logger.error("api", "api request failed", {
        method: "POST",
        path,
        status: response.status,
        requestId,
        durationMs: Math.round(performance.now() - started),
      });
      throw new ApiError(response.status, "POST", path, requestId);
    }
    return (await response.json()) as T;
  } catch (error) {
    if (error instanceof ApiError) throw error;
    logger.error("api", "api request failed", {
      method: "POST",
      path,
      status: 0,
      requestId: null,
      durationMs: Math.round(performance.now() - started),
    });
    throw new ApiError(0, "POST", path, null);
  }
}

export function listSources(subjectId?: string): Promise<Source[]> {
  const query = subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
  return apiGet(`/sources${query}`);
}

export function getSource(id: string): Promise<Source> {
  return apiGet(`/sources/${id}`);
}

export function listFlags(): Promise<{ flags: Record<string, boolean> }> {
  return apiGet("/flags");
}

export interface LibrarySummary {
  storage_used: number;
  storage_quota: number;
  source_count: number;
}

export function librarySummary(): Promise<LibrarySummary> {
  return apiGet("/library/summary");
}

export function uploadSource(input: {
  subjectId: string;
  file: File;
  title?: string;
  kind?: string;
  generateQuestions?: boolean;
  ocr?: boolean;
}): Promise<Source> {
  const form = new FormData();
  form.append("subject_id", input.subjectId);
  form.append("file", input.file);
  if (input.title) form.append("title", input.title);
  if (input.kind) form.append("kind", input.kind);
  if (input.generateQuestions) form.append("generate_questions", "true");
  if (input.ocr) form.append("ocr", "true");
  return uploadRequest("/sources", form);
}

export function deleteSource(id: string): Promise<void> {
  return apiSend("DELETE", `/sources/${id}`);
}

export function reembedSource(id: string): Promise<Source> {
  return apiSend("POST", `/sources/${id}/reembed`);
}

export function listTopics(sourceId: string, studyOnly = false): Promise<Topic[]> {
  const params = new URLSearchParams({ source_id: sourceId });
  if (studyOnly) {
    params.set("study_only", "true");
  }
  return apiGet(`/topics?${params.toString()}`);
}

export function updateTopic(
  id: string,
  input: { title?: string; position?: number; is_core?: boolean },
): Promise<Topic> {
  return apiSend("PATCH", `/topics/${id}`, input);
}

export function listChunks(sourceId: string, topicId?: string): Promise<Chunk[]> {
  const params = new URLSearchParams({ source_id: sourceId });
  if (topicId) params.set("topic_id", topicId);
  return apiGet(`/chunks?${params.toString()}`);
}

export function searchChunks(input: {
  query: string;
  subject_id?: string;
  source_id?: string;
  topic_id?: string;
  limit?: number;
}): Promise<SearchHit[]> {
  return apiSend("POST", "/search", input);
}

export function listProviders(): Promise<AiProvider[]> {
  return apiGet("/ai-providers");
}

export function createProvider(input: {
  name: string;
  kind: string;
  base_url?: string | null;
  api_key?: string | null;
  chat_model: string;
  embedding_model: string;
  embedding_dimensions: number;
}): Promise<AiProvider> {
  return apiSend("POST", "/ai-providers", input);
}

export function updateProvider(
  id: string,
  input: {
    name?: string;
    base_url?: string | null;
    api_key?: string | null;
    clear_api_key?: boolean;
    chat_model?: string;
    embedding_model?: string;
    embedding_dimensions?: number;
  },
): Promise<AiProvider> {
  return apiSend("PATCH", `/ai-providers/${id}`, input);
}

export function deleteProvider(id: string): Promise<void> {
  return apiSend("DELETE", `/ai-providers/${id}`);
}

export function testProvider(providerId?: string): Promise<{ ok: boolean; message: string }> {
  return apiSend("POST", "/ai-providers/test", { provider_id: providerId ?? null });
}

export function setDefaultProvider(providerId: string): Promise<void> {
  return apiSend("POST", "/ai-providers/default", { provider_id: providerId });
}

export interface SessionScope {
  source_ids: string[];
  topic_ids: string[];
  question_ids?: string[];
}

export interface SessionKinds {
  mcq: boolean;
  written: boolean;
}

export interface StudySession {
  id: string;
  subject_id: string;
  scope: SessionScope | Record<string, unknown>;
  grounding_mode: string;
  burst_size: number;
  mode: string;
  started_at: string;
  ended_at: string | null;
  answered_count?: number;
  quiz_length?: number;
  kinds?: SessionKinds;
  application_pct?: number;
  estimated_minutes?: number;
  weak_only?: boolean;
}

export interface QuestionPublic {
  id: string;
  subject_id: string;
  source_id: string | null;
  topic_id: string | null;
  kind: string;
  cognitive_level: string;
  stem: string;
  options: string[] | null;
  criteria?: string[];
  grounding: string;
  citations: {
    type?: string;
    chunk_ids?: string[];
    url?: string;
    excerpt?: string;
  };
  is_gold: boolean;
  gold_status: string;
  status: string;
  generated_by: string | null;
  prompt_version: string | null;
  created_at: string;
}

export interface Question extends QuestionPublic {
  correct_option?: string | null;
  model_answer?: string | null;
  explanation?: string | null;
}

export interface Attempt {
  id: string;
  question_id: string;
  session_id: string;
  answer_text: string | null;
  selected_option: string | null;
  score: number;
  verdict: string;
  feedback: {
    corrections?: string[];
    additions?: string[];
    missing_points?: string[];
    model_answer?: string | null;
  };
  graded_by: string;
  confidence: number | null;
  original_score: number | null;
  original_verdict: string | null;
  time_taken_ms: number | null;
  created_at: string;
}

export interface BurstResponse {
  session: StudySession;
  burst_index: number;
  questions: QuestionPublic[];
  answered_ids: string[];
  partial_error: string | null;
}

export interface AnswerResponse {
  attempt: Attempt;
  question: Question;
  low_confidence: boolean;
}

export interface QuestionSettings {
  default_burst_size: number;
  cognitive_mix: {
    recall: number;
    understand: number;
    apply: number;
    analyze: number;
  };
  default_grounding_mode: string;
}

export interface WebSearchProvider {
  id: string;
  name: string;
  endpoint: string;
  has_api_key: boolean;
  api_key_hint: string | null;
  created_at: string;
  updated_at: string;
}

export function createSession(input: {
  subject_id: string;
  scope: SessionScope;
  grounding_mode: string;
  burst_size?: number;
  resume_session_id?: string;
  mode?: string;
  kinds?: SessionKinds;
  weak_only?: boolean;
  application_pct?: number;
  estimated_minutes?: number;
}): Promise<StudySession> {
  return apiSend("POST", "/sessions", input);
}

export function listOpenSessions(subjectId: string): Promise<StudySession[]> {
  return apiGet(`/sessions?subject_id=${encodeURIComponent(subjectId)}`);
}

export function getSession(id: string): Promise<StudySession> {
  return apiGet(`/sessions/${id}`);
}

export function endSession(id: string): Promise<StudySession> {
  return apiSend("POST", `/sessions/${id}/end`);
}

export function fetchBurst(sessionId: string): Promise<BurstResponse> {
  return apiGet(`/sessions/${sessionId}/burst`);
}

export function submitAnswer(
  sessionId: string,
  input: {
    question_id: string;
    answer_text?: string;
    selected_option?: string;
    time_taken_ms?: number;
    rating?: string;
  },
): Promise<AnswerResponse> {
  return apiSend("POST", `/sessions/${sessionId}/answer`, input);
}

export interface RatingIntervals {
  again: number;
  hard: number;
  good: number;
  easy: number;
}

export function previewIntervals(sessionId: string, questionId: string): Promise<{ question_id: string; intervals: RatingIntervals }> {
  return apiSend("POST", `/sessions/${sessionId}/preview`, { question_id: questionId });
}

export function buryCard(questionId: string): Promise<{ question_id: string; buried_until: string }> {
  return apiSend("POST", `/cards/${questionId}/bury`);
}

export function overrideGrade(
  sessionId: string,
  attemptId: string,
  input: { verdict: string; score?: number },
): Promise<Attempt> {
  return apiSend("POST", `/sessions/${sessionId}/attempts/${attemptId}/override`, input);
}

export function listQuestions(filters: Record<string, string | boolean | undefined>): Promise<Question[]> {
  const params = new URLSearchParams();
  Object.entries(filters).forEach(([key, value]) => {
    if (value === undefined || value === "") return;
    params.set(key, String(value));
  });
  const query = params.toString();
  return apiGet(`/questions${query ? `?${query}` : ""}`);
}

export function getQuestion(id: string): Promise<Question> {
  return apiGet(`/questions/${id}`);
}

export function updateQuestion(
  id: string,
  input: {
    stem?: string;
    options?: string[];
    correct_option?: string;
    model_answer?: string;
    explanation?: string;
    status?: string;
    is_gold?: boolean;
    gold_status?: string;
    cognitive_level?: string;
  },
): Promise<Question> {
  return apiSend("PATCH", `/questions/${id}`, input);
}

export function archiveQuestion(id: string): Promise<Question> {
  return apiSend("POST", `/questions/${id}/archive`);
}

export function flagQuestion(id: string): Promise<Question> {
  return apiSend("POST", `/questions/${id}/flag`);
}

export function deleteQuestion(id: string): Promise<void> {
  return apiSend("DELETE", `/questions/${id}`);
}

export function listGoldQueue(subjectId?: string): Promise<Question[]> {
  const query = subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
  return apiGet(`/questions/gold/queue${query}`);
}

export function reviewGold(id: string, confirm: boolean): Promise<Question> {
  return apiSend("POST", `/questions/${id}/gold-review`, { confirm });
}

export function toggleGold(id: string, isGold: boolean): Promise<Question> {
  return apiSend("POST", `/questions/${id}/gold`, { is_gold: isGold });
}

export function getQuestionSettings(): Promise<QuestionSettings> {
  return apiGet("/question-settings");
}

export function updateQuestionSettings(input: QuestionSettings): Promise<QuestionSettings> {
  return apiSend("PATCH", "/question-settings", input);
}

export function listWebSearchProviders(): Promise<WebSearchProvider[]> {
  return apiGet("/web-search-providers");
}

export function createWebSearchProvider(input: {
  name: string;
  endpoint: string;
  api_key?: string | null;
}): Promise<WebSearchProvider> {
  return apiSend("POST", "/web-search-providers", input);
}

export function updateWebSearchProvider(
  id: string,
  input: {
    name?: string;
    endpoint?: string;
    api_key?: string | null;
    clear_api_key?: boolean;
  },
): Promise<WebSearchProvider> {
  return apiSend("PATCH", `/web-search-providers/${id}`, input);
}

export function deleteWebSearchProvider(id: string): Promise<void> {
  return apiSend("DELETE", `/web-search-providers/${id}`);
}

export function testWebSearchProvider(providerId: string): Promise<{ ok: boolean; message: string }> {
  return apiSend("POST", "/web-search-providers/test", { provider_id: providerId });
}

export function setDefaultWebSearchProvider(providerId: string): Promise<void> {
  return apiSend("POST", "/web-search-providers/default", { provider_id: providerId });
}

// ─── Phase 4 learning ───────────────────────────────────────────────────────

export interface StreakInfo {
  current: number;
  longest: number;
  timezone: string;
  next_days?: number | null;
  next_label?: string | null;
}

export interface DailyGoalProgress {
  date: string;
  answered: number;
  goal: number;
  points_earned: number;
  goal_met: boolean;
}

export interface HeatmapDay {
  date: string;
  questions_answered: number;
  points_earned: number;
  goal_met: boolean;
}

export interface TrendPoint {
  date: string;
  value: number;
}

export interface MasteryRow {
  id: string;
  label: string;
  kind: string;
  retention_estimate: number;
  recent_accuracy: number;
  due_count: number;
  subject_id?: string;
}

export interface Dashboard {
  total_points: number;
  level: number;
  level_progress: number;
  streak: StreakInfo;
  today: DailyGoalProgress;
  due_today: number;
  estimated_review_minutes?: number;
  subjects_due?: number;
  heatmap: HeatmapDay[];
  accuracy_trend: TrendPoint[];
  points_trend: TrendPoint[];
  mastery: MasteryRow[];
  weakest_topics: MasteryRow[];
  recent_tests: FinalTest[];
  mastered_count?: number;
  mastered_delta?: number;
  stability_pct?: number;
  gold_count?: number;
  gold_delta?: number;
  gold_accuracy?: number | null;
  knowledge_score?: number;
  knowledge_score_delta?: number;
  knowledge_band?: string;
}

export interface DueQueueItem {
  question_id: string;
  card_state: {
    id: string;
    question_id: string;
    due: string;
    stability: number;
    difficulty: number;
    state: string;
    reps: number;
    lapses: number;
    last_review: string | null;
    created_at: string;
    updated_at: string;
  };
  overdue_days: number;
  subject_id?: string;
  subject_name?: string;
  question_title?: string;
}

export interface DueQueueLoad {
  items: DueQueueItem[];
  estimated_review_minutes: number;
  mean_stability_days: number;
  subjects_due: number;
}

export interface RatingThresholds {
  again_below: number;
  hard_below: number;
  good_below: number;
}

export interface PointsConfig {
  base_mcq: number;
  base_written: number;
  level_recall: number;
  level_understand: number;
  level_apply: number;
  level_analyze: number;
  gold_multiplier: number;
  streak_bonus_per_day: number;
  streak_bonus_cap: number;
  test_multiplier: number;
  same_day_repeat_multiplier: number;
}

export interface TestDefaults {
  question_count: number;
  time_limit_s: number | null;
  pass_mark: number;
  include_gold: boolean;
  feedback_timing: string;
  navigation: string;
  focus_mode: boolean;
  kind_mcq_pct: number;
  kind_written_pct: number;
}

export interface TutorSettings {
  chunk_words: number;
  check_every_n_chunks: number;
  max_reteach: number;
  max_depth: number;
  application_question_threshold: number;
  daily_points_cap: number;
  session_credit_cap: number;
  idle_days: number;
}

export interface LearningSettings {
  desired_retention: number;
  daily_goal: number;
  new_questions_per_day: number;
  review_new_ratio: number;
  timezone: string;
  rating_thresholds: RatingThresholds;
  points: PointsConfig;
  streak: { daily_goal_questions: number };
  test_defaults: TestDefaults;
  fsrs_weights?: number[] | null;
  maximum_interval_days?: number | null;
  schedule_updated_at?: string | null;
  fsrs_auto_tune?: boolean;
  semester_start?: string | null;
  tutor: TutorSettings;
}

export interface LearningSettingsSources {
  desired_retention: string;
  daily_goal: string;
  new_questions_per_day: string;
  review_new_ratio: string;
  timezone: string;
  points: string;
  test_defaults: string;
  tutor: string;
}

export interface ResolvedLearningSettings {
  settings: LearningSettings;
  sources: LearningSettingsSources;
}

export interface LearningSettingsPatch {
  desired_retention?: number;
  daily_goal?: number;
  new_questions_per_day?: number;
  review_new_ratio?: number;
  timezone?: string;
  rating_thresholds?: RatingThresholds;
  points?: PointsConfig;
  test_defaults?: TestDefaults;
  fsrs_weights?: number[] | null;
  maximum_interval_days?: number | null;
  fsrs_auto_tune?: boolean;
  semester_start?: string | null;
  tutor?: TutorSettings;
}

export interface PointsLedgerEntry {
  id: string;
  amount: number;
  reason: string;
  attempt_id: string | null;
  test_id: string | null;
  multiplier_breakdown: Record<string, unknown>;
  created_at: string;
}

export interface DailyActivity {
  id: string;
  date: string;
  questions_answered: number;
  points_earned: number;
  minutes_studied: number;
  goal_met: boolean;
  retention?: number | null;
  cards_mastered?: number;
}

export interface TestKindMix {
  mcq_pct: number;
  written_pct: number;
}

export interface TestConfig {
  subject_id: string;
  source_ids: string[];
  topic_ids: string[];
  question_count: number;
  time_limit_s: number | null;
  kinds: TestKindMix;
  cognitive_mix: QuestionSettings["cognitive_mix"];
  include_gold: boolean;
  use_existing: boolean;
  pass_mark: number;
  feedback_timing: string;
  navigation: string;
  focus_mode: boolean;
}

export interface FinalTest {
  id: string;
  subject_id: string;
  config: Record<string, unknown>;
  status: string;
  started_at: string | null;
  submitted_at: string | null;
  time_limit_s: number | null;
  score: number | null;
  pass: boolean | null;
  integrity_status: string;
  created_at: string;
  updated_at: string;
  title?: string;
  format?: string;
  answered_count?: number;
  time_taken_s?: number | null;
  exit_count?: number;
}

export interface TestDetail {
  test: FinalTest;
  questions: QuestionPublic[];
  answered_count?: number;
}

export interface TestAnswerResponse {
  attempt: Attempt;
  question: Question;
}

export interface IntegrityEvent {
  id: string;
  test_id: string;
  kind: string;
  at: string;
  meta: Record<string, unknown>;
  duration_s?: number | null;
}

export interface TopicBreakdown {
  topic_id: string | null;
  topic_title: string;
  answered: number;
  correct: number;
  average_score: number;
}

export interface RubricCriterion {
  name: string;
  satisfied: boolean;
  weight: number;
}

export interface TestQuestionResult {
  question_id: string;
  position: number;
  attempt: Attempt | null;
  question: Question;
  points?: number;
  points_max?: number;
  rubric?: RubricCriterion[];
}

export interface TestResults {
  test: FinalTest;
  score: number;
  pass: boolean;
  time_taken_s: number | null;
  per_question: TestQuestionResult[];
  topic_breakdown: TopicBreakdown[];
  integrity_timeline: IntegrityEvent[];
}

function subjectQuery(subjectId?: string): string {
  return subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
}

export function getDashboard(): Promise<Dashboard> {
  return apiGet("/dashboard");
}

export async function getDueQueue(subjectId?: string): Promise<DueQueueItem[]> {
  const body = await apiGet<DueQueueItem[] | DueQueueLoad>(`/due-queue${subjectQuery(subjectId)}`);
  return Array.isArray(body) ? body : body.items;
}

export function getDueQueueLoad(subjectId?: string): Promise<DueQueueItem[] | DueQueueLoad> {
  return apiGet(`/due-queue${subjectQuery(subjectId)}`);
}

export interface ForecastDay {
  date: string;
  count: number;
}

export function getDueForecast(days = 7): Promise<{ timezone: string; days: ForecastDay[] }> {
  return apiGet(`/due-queue/forecast?days=${days}`);
}

export function getDueProjection(desiredRetention: number): Promise<{
  desired_retention: number;
  projected_daily_cards: number;
}> {
  return apiGet(`/due-queue/projection?desired_retention=${desiredRetention}`);
}

export interface NextBatch {
  title: string | null;
  reason: string | null;
  question_ids: string[];
  estimated_minutes: number;
  points_multiplier: number;
}

export function getNextBatch(): Promise<NextBatch> {
  return apiGet("/due-queue/next-batch");
}

export function resetFsrs(): Promise<ResolvedLearningSettings> {
  return apiSend("POST", "/learning-settings/reset-fsrs");
}

export function optimizeFsrs(): Promise<{ job_id: string }> {
  return apiSend("POST", "/learning-settings/optimize");
}

export function getJob(id: string): Promise<{ id: string; status: string; error: string | null; progress: number }> {
  return apiGet(`/jobs/${id}`);
}

export interface ImportItem {
  id: string;
  file_name: string;
  subject_id: string;
  subject_name: string;
  status: string;
  created_at: string;
  deleted_at: string | null;
}

export function listImports(): Promise<{ items: ImportItem[]; limit: number; offset: number; has_more: boolean }> {
  return apiGet("/sources/imports");
}

export function importSourceUrl(input: { subject_id: string; url: string; title?: string }): Promise<Source> {
  return apiSend("POST", "/sources/url", input);
}

export function cancelSource(id: string): Promise<{ id: string; status: string }> {
  return apiSend("POST", `/sources/${id}/cancel`);
}

export function retrySource(id: string): Promise<Source> {
  return apiSend("POST", `/sources/${id}/retry`);
}

export function getLearningSettings(subjectId?: string): Promise<ResolvedLearningSettings> {
  return apiGet(`/learning-settings${subjectQuery(subjectId)}`);
}

export function updateLearningSettings(
  patch: LearningSettingsPatch,
  subjectId?: string,
): Promise<ResolvedLearningSettings> {
  return apiSend("PATCH", `/learning-settings${subjectQuery(subjectId)}`, patch);
}

export interface TutorOutlineStep {
  id: string;
  index: number;
  title: string;
  provenance: "from_source" | "supplemented";
  state?: "done" | "current" | "upcoming";
}

export type TutorSectionState = "done" | "current" | "upcoming";

export interface TutorSectionView {
  index: number;
  title: string;
  state: TutorSectionState;
}

export interface TutorLessonCard {
  title: string;
  summary: string;
  key_points: string[];
  did_you_know: string | null;
  example: string | null;
  pitfall: string | null;
  prerequisite: string | null;
  must_know: string[];
  web_notes: { title: string; summary: string; url: string }[];
  source: "ai" | "extractive";
}

export interface TutorPageRef {
  source_id: string;
  page: number;
  label: string;
}

export interface TutorChunkExtra {
  id: string;
  provenance: "from_source" | "supplemented";
  text: string;
}

export interface TutorChunkView {
  id: string;
  text: string;
  provenance: "from_source" | "supplemented";
  citations: QuestionPublic["citations"];
  depth: number;
  lesson?: TutorLessonCard | null;
  pages?: TutorPageRef[];
  extras?: TutorChunkExtra[];
}

export interface TutorMessage {
  id: string;
  role: "user" | "assistant" | "system";
  content: string;
  chunk_id: string | null;
  streaming_finished: boolean;
  created_at: string;
}

export interface TutorSessionView {
  session_id: string;
  ended_at?: string | null;
  step: number;
  phase: "teaching" | "pending_check" | "gate_passed" | "gate_failed" | "topic_done";
  subject_id: string;
  topic_id: string;
  topic_title: string;
  model_mode: string;
  ai_available: boolean;
  run_id: string;
  needs_review: boolean;
  credit_blocked: boolean;
  credit_used: number;
  session_credit_cap: number;
  depth_reached: number;
  max_depth: number;
  chunks_seen: number;
  checks_served: number;
  replayed: boolean;
  suggest_move_on: boolean;
  outline: TutorOutlineStep[];
  sections?: TutorSectionView[];
  progress?: { completed: number; total: number };
  lesson_complete?: boolean;
  current_chunk: TutorChunkView | null;
  pending_check: {
    covers_chunk_id: string;
    provenance: "from_source" | "supplemented";
    is_reteach_followup: boolean;
    question: QuestionPublic | null;
  } | null;
  application_question: QuestionPublic | null;
  messages: TutorMessage[];
  gate: { passed: boolean; needs_review: boolean } | null;
  feedback?: {
    score: number;
    question_id: string;
    provenance: string | null;
    correct?: boolean;
    correct_option?: string | null;
    explanation?: string | null;
    model_answer?: string | null;
  };
}

export interface JournalEntry {
  id: string;
  session_id: string;
  subject_id: string;
  topic_id: string;
  topic_title: string;
  felt: string;
  improve: string;
  direction: string;
  created_at: string;
}

export interface LearnerGoal {
  id: string;
  scope: "account" | "subject" | "topic";
  subject_id: string | null;
  topic_id: string | null;
  text: string;
  active: boolean;
  created_at: string;
}

export interface ShakyConcept {
  concept: string;
  topic_id: string | null;
  topic_title: string | null;
  misses: number;
  last_outcome: "understood" | "shaky" | "missed";
  last_seen: string;
  source: "tutor" | "quiz";
}

export interface LearnedConcept {
  concept: string;
  topic_id: string | null;
  topic_title: string | null;
  understood_count: number;
  last_seen: string;
}

export interface SavedQuestion {
  id: string;
  question_id: string;
  subject_id: string;
  stem: string;
  options: string[] | Record<string, string> | null;
  correct_option: string | null;
  model_answer: string | null;
  explanation: string | null;
  user_answer: string | null;
  correct: boolean | null;
  note: string | null;
  created_at: string;
}

function scopeQuery(params: Record<string, string | undefined>): string {
  const entries = Object.entries(params).filter(([, value]) => value);
  if (entries.length === 0) return "";
  return `?${entries.map(([key, value]) => `${key}=${encodeURIComponent(value as string)}`).join("&")}`;
}

export function saveTutorJournal(
  sessionId: string,
  input: { felt: string; improve: string; direction: string },
): Promise<{ id: string }> {
  return apiSend("POST", `/tutor/sessions/${sessionId}/journal`, input);
}

export async function listJournal(scope: { subject_id?: string; topic_id?: string } = {}): Promise<JournalEntry[]> {
  const body = await apiGet<{ items: JournalEntry[] }>(`/journal${scopeQuery(scope)}`);
  return body.items;
}

export async function listLearnerGoals(
  scope: { subject_id?: string; topic_id?: string } = {},
): Promise<LearnerGoal[]> {
  const body = await apiGet<{ items: LearnerGoal[] }>(`/learner-goals${scopeQuery(scope)}`);
  return body.items;
}

export function createLearnerGoal(input: {
  scope: LearnerGoal["scope"];
  subject_id?: string;
  topic_id?: string;
  text: string;
}): Promise<LearnerGoal> {
  return apiSend("POST", "/learner-goals", input);
}

export function updateLearnerGoal(id: string, patch: { text?: string; active?: boolean }): Promise<LearnerGoal> {
  return apiSend("PATCH", `/learner-goals/${id}`, patch);
}

export function deleteLearnerGoal(id: string): Promise<void> {
  return apiSend("DELETE", `/learner-goals/${id}`);
}

export async function listShakyConcepts(
  scope: { subject_id?: string; topic_id?: string } = {},
): Promise<ShakyConcept[]> {
  const body = await apiGet<{ items: ShakyConcept[] }>(`/learning/concepts${scopeQuery({ status: "shaky", ...scope })}`);
  return body.items;
}

export async function listLearnedConcepts(
  scope: { subject_id?: string; topic_id?: string } = {},
): Promise<LearnedConcept[]> {
  const body = await apiGet<{ items: LearnedConcept[] }>(`/learning/learned${scopeQuery(scope)}`);
  return body.items;
}

export function saveQuestion(input: {
  question_id: string;
  session_id?: string;
  user_answer?: string;
  correct?: boolean;
  note?: string;
}): Promise<SavedQuestion> {
  return apiSend("POST", "/saved-questions", input);
}

export async function listSavedQuestions(subjectId?: string): Promise<SavedQuestion[]> {
  const body = await apiGet<{ items: SavedQuestion[] }>(`/saved-questions${scopeQuery({ subject_id: subjectId })}`);
  return body.items;
}

export function updateSavedQuestion(id: string, patch: { note: string }): Promise<SavedQuestion> {
  return apiSend("PATCH", `/saved-questions/${id}`, patch);
}

export function deleteSavedQuestion(id: string): Promise<void> {
  return apiSend("DELETE", `/saved-questions/${id}`);
}

/** Resolves to null when the question has not been saved. */
export async function getSavedQuestionByQuestion(questionId: string): Promise<SavedQuestion | null> {
  try {
    return await apiGet<SavedQuestion>(`/saved-questions/by-question/${encodeURIComponent(questionId)}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return null;
    throw error;
  }
}

export async function chatAboutSavedQuestion(
  id: string,
  text: string,
  history: { role: "user" | "assistant"; content: string }[] = [],
): Promise<string> {
  const body = await apiSend<{ reply: string }>("POST", `/saved-questions/${id}/chat`, { text, history });
  return body.reply;
}

export interface TutorSessionSummary {
  id: string;
  subject_id: string;
  topic_id: string;
  scope_topic_ids?: string[];
  /** Present on current API; older binaries may omit it. */
  topic_title?: string;
  run_id: string;
  step: number;
  outline_step?: number;
  outline_total?: number;
  ended_at: string | null;
  credit_blocked: boolean;
  last_activity_at: string;
}

export function listTutorSessions(): Promise<TutorSessionSummary[]> {
  return apiGet("/tutor/sessions");
}

export function startTutorSession(input: {
  subject_id: string;
  topic_id?: string;
  topic_ids?: string[];
}): Promise<TutorSessionView> {
  return apiSend("POST", "/tutor/sessions", input);
}

export function getTutorSession(id: string): Promise<TutorSessionView> {
  return apiGet(`/tutor/sessions/${id}`);
}

export function tutorAct(
  id: string,
  input: { action: string; action_id: string; expected_step: number },
): Promise<TutorSessionView> {
  return apiSend("POST", `/tutor/sessions/${id}/act`, input);
}

export function tutorAnswer(
  id: string,
  input: {
    action_id: string;
    expected_step: number;
    question_id: string;
    selected_option?: string;
    answer_text?: string;
  },
): Promise<TutorSessionView> {
  return apiSend("POST", `/tutor/sessions/${id}/answer`, input);
}

export function restartTutorSession(
  id: string,
  input: { action_id: string; expected_step: number },
): Promise<TutorSessionView> {
  return apiSend("POST", `/tutor/sessions/${id}/restart`, { action: "restart", ...input });
}

export async function tutorChat(id: string, text: string): Promise<string> {
  const started = performance.now();
  const response = await fetch(`${apiBase()}/tutor/sessions/${id}/chat`, {
    method: "POST",
    credentials: "include",
    headers: {
      Accept: "text/event-stream",
      "Content-Type": "application/json",
      ...clientHeaders(),
    },
    body: JSON.stringify({ text }),
  });
  if (!response.ok) {
    logger.error("api", "api request failed", {
      method: "POST",
      path: `/tutor/sessions/${id}/chat`,
      status: response.status,
      requestId: response.headers.get("x-request-id"),
      durationMs: Math.round(performance.now() - started),
    });
    throw new ApiError(response.status, "POST", `/tutor/sessions/${id}/chat`, response.headers.get("x-request-id"));
  }
  const raw = await response.text();
  const tokens: string[] = [];
  for (const block of raw.split("\n\n")) {
    const line = block.trim();
    if (!line.startsWith("data:")) continue;
    const payload = JSON.parse(line.slice(5).trim()) as { token?: string; done?: boolean };
    if (payload.token) tokens.push(payload.token);
  }
  return tokens.join(" ");
}

export function getPointsLedger(limit = 50): Promise<PointsLedgerEntry[]> {
  return apiGet(`/points-ledger?limit=${limit}`);
}

export function getStreak(): Promise<StreakInfo> {
  return apiGet("/streak");
}

export function getDailyActivity(from?: string, to?: string): Promise<DailyActivity[]> {
  const params = new URLSearchParams();
  if (from) params.set("from", from);
  if (to) params.set("to", to);
  const query = params.toString();
  return apiGet(`/daily-activity${query ? `?${query}` : ""}`);
}

export function clearLearningOverride(subjectId: string): Promise<ResolvedLearningSettings> {
  return apiSend("DELETE", `/learning-settings/overrides?subject_id=${encodeURIComponent(subjectId)}`);
}

export interface UpcomingTest {
  subject_id: string | null;
  exam_on: string | null;
  days_until: number | null;
  readiness: number;
  readiness_delta: number;
  band: string;
  target: number;
}

export function getUpcomingTest(subjectId?: string): Promise<UpcomingTest> {
  const query = subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
  return apiGet(`/tests/upcoming${query}`);
}

export interface ConceptCounts {
  mastered: number;
  total: number;
}

export function getConcepts(subjectId?: string): Promise<ConceptCounts> {
  const query = subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
  return apiGet(`/analytics/concepts${query}`);
}

export interface SyllabusModule {
  id: string;
  title: string;
  parent_id: string | null;
  position: number;
  is_core: boolean;
  card_count: number;
  mastered_count: number;
  mastery_pct: number;
  status: string;
  stability_band: string;
  lapse_count: number;
}

export interface Syllabus {
  subject_id: string;
  category: string | null;
  covered_topics: number;
  total_topics: number;
  modules: SyllabusModule[];
}

export function getSyllabus(subjectId: string, lapsesOnly = false): Promise<Syllabus> {
  const query = lapsesOnly ? "?lapses=true" : "";
  return apiGet(`/subjects/${subjectId}/syllabus${query}`);
}

export interface SubjectProgress {
  subject_id: string;
  category: string | null;
  chapter_id: string | null;
  chapter_title: string | null;
  completion_pct: number;
  mastered_count: number;
  card_count: number;
  note_count: number;
  last_studied_at: string | null;
}

export function getSubjectProgress(subjectId: string): Promise<SubjectProgress> {
  return apiGet(`/subjects/${subjectId}/progress`);
}

export interface ResumePlan {
  subject_id: string;
  topic_ids: string[];
}

export function getResumePlan(subjectId: string): Promise<ResumePlan> {
  return apiGet(`/subjects/${subjectId}/resume`);
}

export interface RetentionReport {
  retention: number;
  retention_delta: number;
  desired_retention: number;
  by_elapsed_day: { elapsed_days: number; retention: number }[];
}

export function getRetention(): Promise<RetentionReport> {
  return apiGet("/analytics/retention");
}

export async function downloadDeck(subjectId?: string): Promise<void> {
  const query = subjectId ? `?subject_id=${encodeURIComponent(subjectId)}` : "";
  const path = `/exports/deck${query}`;
  const response = await fetch(`${apiBase()}${path}`, {
    credentials: "include",
    headers: { Accept: "application/json", ...clientHeaders() },
  });
  if (!response.ok) {
    throw new ApiError(response.status, "GET", path, response.headers.get("x-request-id"));
  }
  const blob = await response.blob();
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = "deck.json";
  link.click();
  URL.revokeObjectURL(url);
}

export function createTest(
  config: TestConfig,
  extras?: { title?: string; format?: string },
): Promise<FinalTest> {
  return apiSend("POST", "/tests", { ...config, ...extras });
}

export function listTests(subjectId?: string): Promise<FinalTest[]> {
  return apiGet(`/tests${subjectQuery(subjectId)}`);
}

export function getTest(id: string): Promise<TestDetail> {
  return apiGet(`/tests/${id}`);
}

export function startTest(id: string): Promise<FinalTest> {
  return apiSend("POST", `/tests/${id}/start`);
}

export function answerTest(
  id: string,
  input: {
    question_id: string;
    answer_text?: string;
    selected_option?: string;
    time_taken_ms?: number;
  },
): Promise<TestAnswerResponse> {
  return apiSend("POST", `/tests/${id}/answer`, input);
}

export function submitTest(id: string): Promise<FinalTest> {
  return apiSend("POST", `/tests/${id}/submit`);
}

export function expireTest(id: string): Promise<FinalTest> {
  return apiSend("POST", `/tests/${id}/expire`);
}

export function postIntegrityEvent(
  id: string,
  input: { kind: string; at?: string; meta?: Record<string, unknown> },
): Promise<IntegrityEvent> {
  return apiSend("POST", `/tests/${id}/integrity-events`, input);
}

export function getTestResults(id: string): Promise<TestResults> {
  return apiGet(`/tests/${id}/results`);
}

export async function advanceClock(input: {
  seconds?: number;
  hours?: number;
  days?: number;
}): Promise<{ now: string } | null> {
  try {
    return await apiSend("POST", "/dev/clock/advance", input);
  } catch (error) {
    if (error instanceof ApiError && (error.status === 404 || error.status === 400)) return null;
    throw error;
  }
}

// ─── Phase 5 account, sync, credits, export ─────────────────────────────────

export interface UserAccount {
  id: string;
  email: string;
  email_verified: boolean;
  created_at: string;
  updated_at: string;
}

export interface AuthSessionPublic {
  id: string;
  user_id: string;
  kind: string;
  user_agent: string | null;
  created_at: string;
  expires_at: string;
  revoked_at: string | null;
}

export interface AuthMe {
  user: UserAccount;
  sessions: AuthSessionPublic[];
}

export interface SignInResponse {
  user: UserAccount;
  session: AuthSessionPublic;
  bearer_token?: string;
}

export type SyncState = "synced" | "syncing" | "offline" | "error";

export interface SyncDeviceSummary {
  device_id: string;
  last_sync_at: string;
}

export interface SyncStatus {
  state: SyncState;
  last_sync_at: string | null;
  message: string | null;
  encrypted?: boolean;
  devices?: SyncDeviceSummary[];
}

export interface SyncRecord {
  table: string;
  id: string;
  user_id: string | null;
  version: number;
  updated_at: string;
  deleted_at: string | null;
  payload: Record<string, unknown>;
}

export interface SyncPullResponse {
  records: SyncRecord[];
  next_cursor: string | null;
  has_more: boolean;
}

export interface SyncPushResponse {
  accepted: number;
  conflicts: number;
  errors: string[];
}

export interface CreditsAutoReload {
  enabled: boolean;
  threshold: number | null;
  amount: number | null;
}

export interface CreditsBalance {
  balance: number;
  reserved: number;
  available: number;
  tier?: string;
  reset_at?: string | null;
  auto_reload?: CreditsAutoReload;
}

export interface CreditsLedgerEntry {
  id: string;
  user_id: string;
  amount: number;
  kind: string;
  reference: string | null;
  created_at: string;
  title?: string | null;
  detail?: string | null;
}

export interface ExportPayload {
  exported_at: string;
  user_id: string | null;
  subjects: Subject[];
  settings: Setting[];
  profiles: LocalProfile[];
}

export function signUp(input: { email: string; password: string }): Promise<UserAccount> {
  return apiSend("POST", "/auth/sign-up", input);
}

export async function signIn(input: { email: string; password: string }): Promise<SignInResponse> {
  const response = await apiSend<SignInResponse>("POST", "/auth/sign-in", input);
  if (response.bearer_token) setBearerToken(response.bearer_token);
  return response;
}

export async function getAuthMe(): Promise<AuthMe | null> {
  try {
    return await apiGet<AuthMe>("/auth/me");
  } catch (error) {
    if (error instanceof ApiError && (error.status === 401 || error.status === 403)) return null;
    throw error;
  }
}

export function verifyEmail(token: string): Promise<void> {
  return apiSend("POST", "/auth/verify", { token });
}

export function requestPasswordReset(email: string): Promise<void> {
  return apiSend("POST", "/auth/password-reset", { email });
}

export function confirmPasswordReset(input: { token: string; new_password: string }): Promise<void> {
  return apiSend("POST", "/auth/password-reset/confirm", input);
}

export async function authLogout(): Promise<void> {
  try {
    await apiSend("POST", "/auth/logout");
  } finally {
    setBearerToken(null);
  }
}

export function authLogoutAll(): Promise<void> {
  return apiSend("POST", "/auth/logout-all");
}

export function deleteAccount(): Promise<void> {
  return apiSend("POST", "/auth/delete-account");
}

export function linkLocalData(confirm: boolean): Promise<{ rows_linked: number }> {
  return apiSend("POST", "/auth/link-local", { confirm });
}

export function getSyncStatus(): Promise<SyncStatus> {
  return apiGet("/sync/status");
}

export function syncPull(input: {
  device_id: string;
  cursor?: string | null;
  limit?: number;
}): Promise<SyncPullResponse> {
  return apiSend("POST", "/sync/pull", {
    device_id: input.device_id,
    cursor: input.cursor ?? null,
    limit: input.limit,
  });
}

export function syncPush(input: { device_id: string; records: SyncRecord[] }): Promise<SyncPushResponse> {
  return apiSend("POST", "/sync/push", { device_id: input.device_id, records: input.records });
}

export function getCreditsBalance(): Promise<CreditsBalance> {
  return apiGet("/credits/balance");
}

export function getCreditsLedger(): Promise<CreditsLedgerEntry[]> {
  return apiGet("/credits/ledger");
}

export function topupCredits(input: { amount_credits: number; idempotency_key: string }): Promise<CreditsLedgerEntry> {
  return apiSend("POST", "/credits/topup", input);
}

export function fetchExport(): Promise<ExportPayload> {
  return apiGet("/export");
}

// ─── Phase 4 UI gaps ───────────────────────────────────────────────────────────

export interface InferenceModeView {
  mode: string;
  provider_id: string | null;
  has_api_key?: boolean | null;
  api_key_hint?: string | null;
  platform_key_configured: boolean;
}

export function getInferenceMode(): Promise<InferenceModeView> {
  return apiGet("/inference-mode");
}

export function putInferenceMode(input: { mode: string; provider_id?: string | null }): Promise<InferenceModeView> {
  return apiSend("PUT", "/inference-mode", input);
}

export function testInferenceMode(): Promise<{ ok: boolean }> {
  return apiSend("POST", "/inference-mode/test", {});
}

export interface SearchAnswerCitation {
  hit_id: string;
  source_id: string;
  page_ref: string | null;
  quote: string;
}

export function searchAnswer(input: {
  question: string;
  subject_id?: string;
  source_id?: string;
  topic_id?: string;
  limit?: number;
}): Promise<{ answer: string; citations: SearchAnswerCitation[] }> {
  return apiSend("POST", "/search/answer", input);
}

export interface FinishedQuizRow {
  id: string;
  subject_id: string;
  concept: string;
  score: number | null;
  passed: boolean;
  duration_s: number | null;
  ended_at: string | null;
}

export interface FinishedSessionsPage {
  items: FinishedQuizRow[];
  limit: number;
  offset: number;
  has_more: boolean;
}

export function listFinishedSessions(input?: {
  subject_id?: string;
  pass?: boolean;
  limit?: number;
  offset?: number;
}): Promise<FinishedSessionsPage> {
  const params = new URLSearchParams({ status: "finished" });
  if (input?.subject_id) params.set("subject_id", input.subject_id);
  if (input?.pass !== undefined) params.set("pass", input.pass ? "true" : "false");
  if (input?.limit !== undefined) params.set("limit", String(input.limit));
  if (input?.offset !== undefined) params.set("offset", String(input.offset));
  return apiGet(`/sessions?${params.toString()}`);
}

export interface SessionRecommendation {
  subject_id: string;
  category: string | null;
  due_at: string | null;
  last_score: number | null;
  weak_topic_ids: string[];
}

export function getSessionRecommendation(subjectId: string): Promise<SessionRecommendation> {
  return apiGet(`/sessions/recommendation?subject_id=${encodeURIComponent(subjectId)}`);
}

export function retakeSession(sessionId: string): Promise<StudySession> {
  return apiSend("POST", `/sessions/${sessionId}/retake`);
}

export async function downloadTestResultsExport(testId: string): Promise<void> {
  const path = `/tests/${testId}/results.export`;
  const response = await fetch(`${apiBase()}${path}`, {
    credentials: "include",
    headers: { Accept: "application/json", ...clientHeaders() },
  });
  if (!response.ok) {
    throw new ApiError(response.status, "GET", path, response.headers.get("x-request-id"));
  }
  const blob = await response.blob();
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `test-${testId}-results.json`;
  link.click();
  URL.revokeObjectURL(url);
}

export function createCardsFromMistakes(testId: string): Promise<{ question_ids: string[] }> {
  return apiSend("POST", `/tests/${testId}/cards-from-mistakes`, {});
}

// ─── Phase 5 UI gaps ───────────────────────────────────────────────────────────

export function putCreditsAutoReload(input: CreditsAutoReload): Promise<CreditsBalance> {
  return apiSend("PUT", "/credits/auto-reload", input);
}

export async function downloadCreditsLedgerCsv(): Promise<void> {
  const path = "/credits/ledger.csv";
  const response = await fetch(`${apiBase()}${path}`, {
    credentials: "include",
    headers: { Accept: "text/csv", ...clientHeaders() },
  });
  if (!response.ok) {
    throw new ApiError(response.status, "GET", path, response.headers.get("x-request-id"));
  }
  const blob = await response.blob();
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = "credits-ledger.csv";
  link.click();
  URL.revokeObjectURL(url);
}

export interface AnalyticsWindow {
  semester_start: string | null;
  from: string | null;
  to: string | null;
}

export function getAnalyticsWindow(): Promise<AnalyticsWindow> {
  return apiGet("/analytics/window");
}

export interface StudyTimeReport {
  total_minutes: number;
  by_subject: { subject_id: string; name: string; minutes: number }[];
  by_modality: { review: number; quiz: number; test: number; ingest: number };
  by_hour?: number[];
  peak: { start_hour: number; end_hour: number; minutes: number } | null;
}

export function getStudyTime(from: string, to: string): Promise<StudyTimeReport> {
  const params = new URLSearchParams({ from, to });
  return apiGet(`/analytics/study-time?${params.toString()}`);
}

export interface QuizSubjectInsight {
  subject_id: string;
  name: string;
  answered: number;
  accuracy: number;
  early_accuracy: number | null;
  late_accuracy: number | null;
  delta_pts: number | null;
  hard_and_correct: number;
  band: "strong" | "stable" | "review" | "weak";
}

export interface QuizInsightsReport {
  headline: string;
  answered: number;
  accuracy: number | null;
  hard_and_correct: number;
  slow_and_correct: number;
  unsure_and_correct: number;
  marked_hard_and_correct: number;
  comebacks: number;
  quiz_accuracy: number | null;
  test_accuracy: number | null;
  subjects: QuizSubjectInsight[];
}

export function getQuizInsights(): Promise<QuizInsightsReport> {
  return apiGet("/analytics/quizzes");
}

export interface PointsBreakdown {
  from: string;
  to: string;
  total: number;
  reviews: number;
  quizzes: number;
  gold: number;
  streak: number;
}

export function getPointsBreakdown(from: string, to: string): Promise<PointsBreakdown> {
  const params = new URLSearchParams({ from, to });
  return apiGet(`/points/breakdown?${params.toString()}`);
}

export async function downloadAnalyticsExport(from: string, to: string): Promise<void> {
  const params = new URLSearchParams({ from, to });
  const path = `/exports/analytics?${params.toString()}`;
  const response = await fetch(`${apiBase()}${path}`, {
    credentials: "include",
    headers: { Accept: "application/json", ...clientHeaders() },
  });
  if (!response.ok) {
    throw new ApiError(response.status, "GET", path, response.headers.get("x-request-id"));
  }
  const blob = await response.blob();
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `analytics-${from}-${to}.json`;
  link.click();
  URL.revokeObjectURL(url);
}

export type ActivityKind = "upload" | "quiz" | "gold" | "review" | "test";

export interface ActivityItem {
  kind: ActivityKind;
  title: string;
  detail: string;
  occurred_at: string;
}

export interface ActivityPage {
  items: ActivityItem[];
  limit: number;
  offset: number;
  has_more: boolean;
}

export function listActivity(limit = 50, offset = 0): Promise<ActivityPage> {
  const params = new URLSearchParams({
    limit: String(limit),
    offset: String(offset),
  });
  return apiGet(`/activity?${params.toString()}`);
}
