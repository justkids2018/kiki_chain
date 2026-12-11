-- Kiki AI Voice learning sessions, events, memory and provider usage audit.
-- Additive migration: existing scene progress and reward tables remain authoritative.

CREATE TABLE IF NOT EXISTS ai_voice_sessions (
  id VARCHAR(36) PRIMARY KEY,
  user_id VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  scene_id VARCHAR(64) NOT NULL REFERENCES scenes(id) ON DELETE CASCADE,
  create_idempotency_key VARCHAR(128) NOT NULL,
  status VARCHAR(20) NOT NULL DEFAULT 'active',
  entry_source VARCHAR(24) NOT NULL,
  preferred_language VARCHAR(16) NOT NULL DEFAULT 'bilingual',
  current_item_id VARCHAR(128),
  current_action JSONB,
  next_sequence INTEGER NOT NULL DEFAULT 1,
  model_call_count INTEGER NOT NULL DEFAULT 0,
  voice_call_count INTEGER NOT NULL DEFAULT 0,
  summary JSONB,
  prompt_version VARCHAR(32) NOT NULL DEFAULT 'kiki-teacher-v1',
  llm_provider VARCHAR(32),
  speech_provider VARCHAR(32),
  started_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
  last_activity_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
  expires_at TIMESTAMPTZ NOT NULL DEFAULT (CURRENT_TIMESTAMP + INTERVAL '30 minutes'),
  completed_at TIMESTAMPTZ,
  CONSTRAINT ai_voice_sessions_status_check
    CHECK (status IN ('active', 'completed', 'expired', 'cancelled')),
  CONSTRAINT ai_voice_sessions_language_check
    CHECK (preferred_language IN ('zh', 'en', 'bilingual')),
  CONSTRAINT ai_voice_sessions_create_idempotency_unique
    UNIQUE (user_id, create_idempotency_key)
);

CREATE INDEX IF NOT EXISTS idx_ai_voice_sessions_user_activity
  ON ai_voice_sessions(user_id, last_activity_at DESC);
CREATE INDEX IF NOT EXISTS idx_ai_voice_sessions_active_expiry
  ON ai_voice_sessions(expires_at) WHERE status = 'active';

CREATE TABLE IF NOT EXISTS ai_voice_events (
  id BIGSERIAL PRIMARY KEY,
  session_id VARCHAR(36) NOT NULL REFERENCES ai_voice_sessions(id) ON DELETE CASCADE,
  user_id VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  scene_id VARCHAR(64) NOT NULL REFERENCES scenes(id) ON DELETE CASCADE,
  idempotency_key VARCHAR(128) NOT NULL,
  action_id VARCHAR(64) NOT NULL,
  action_sequence INTEGER NOT NULL,
  event_type VARCHAR(32) NOT NULL,
  item_id VARCHAR(128),
  result VARCHAR(24) NOT NULL,
  hint_count INTEGER NOT NULL DEFAULT 0,
  metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
  response JSONB NOT NULL DEFAULT '{}'::jsonb,
  client_occurred_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT ai_voice_events_result_check
    CHECK (result IN ('correct', 'incorrect', 'uncertain', 'completed', 'skipped')),
  CONSTRAINT ai_voice_events_idempotency_unique
    UNIQUE (session_id, idempotency_key)
);

CREATE INDEX IF NOT EXISTS idx_ai_voice_events_session_sequence
  ON ai_voice_events(session_id, action_sequence);
CREATE INDEX IF NOT EXISTS idx_ai_voice_events_user_item
  ON ai_voice_events(user_id, item_id, created_at DESC);

CREATE TABLE IF NOT EXISTS ai_voice_learning_memory (
  user_id VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  scene_id VARCHAR(64) NOT NULL REFERENCES scenes(id) ON DELETE CASCADE,
  item_id VARCHAR(128) NOT NULL,
  independent_correct_count INTEGER NOT NULL DEFAULT 0,
  prompted_count INTEGER NOT NULL DEFAULT 0,
  incorrect_count INTEGER NOT NULL DEFAULT 0,
  speak_count INTEGER NOT NULL DEFAULT 0,
  stroke_view_count INTEGER NOT NULL DEFAULT 0,
  writing_count INTEGER NOT NULL DEFAULT 0,
  mastery_score SMALLINT NOT NULL DEFAULT 0,
  last_result VARCHAR(24),
  last_learned_at TIMESTAMPTZ,
  next_review_at TIMESTAMPTZ,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (user_id, scene_id, item_id),
  CONSTRAINT ai_voice_memory_mastery_check
    CHECK (mastery_score BETWEEN 0 AND 100)
);

CREATE INDEX IF NOT EXISTS idx_ai_voice_memory_review
  ON ai_voice_learning_memory(user_id, next_review_at, mastery_score);

CREATE TABLE IF NOT EXISTS ai_voice_provider_calls (
  id BIGSERIAL PRIMARY KEY,
  user_id VARCHAR(32) REFERENCES users(id) ON DELETE SET NULL,
  session_id VARCHAR(36) REFERENCES ai_voice_sessions(id) ON DELETE SET NULL,
  call_type VARCHAR(32) NOT NULL,
  provider VARCHAR(32) NOT NULL,
  model VARCHAR(96),
  status VARCHAR(24) NOT NULL,
  latency_ms INTEGER NOT NULL DEFAULT 0,
  input_tokens INTEGER NOT NULL DEFAULT 0,
  output_tokens INTEGER NOT NULL DEFAULT 0,
  audio_duration_ms INTEGER NOT NULL DEFAULT 0,
  synthesized_characters INTEGER NOT NULL DEFAULT 0,
  cache_hit BOOLEAN NOT NULL DEFAULT FALSE,
  error_code VARCHAR(64),
  created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_ai_voice_provider_calls_created
  ON ai_voice_provider_calls(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_ai_voice_provider_calls_session
  ON ai_voice_provider_calls(session_id, created_at);

CREATE TABLE IF NOT EXISTS ai_voice_tts_cache (
  cache_key VARCHAR(64) PRIMARY KEY,
  provider VARCHAR(32) NOT NULL,
  model VARCHAR(96) NOT NULL,
  voice VARCHAR(128) NOT NULL,
  language VARCHAR(16),
  audio_url TEXT NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  synthesized_characters INTEGER NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_ai_voice_tts_cache_expiry
  ON ai_voice_tts_cache(expires_at);
