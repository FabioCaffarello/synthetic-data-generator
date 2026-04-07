//! Session manager for streaming lifecycle
//!
//! Manages the lifecycle of streaming sessions: Starting -> Active -> Draining -> Closed.
//! Enforces maximum concurrent session limits.

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use uuid::Uuid;

/// Session lifecycle states
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SessionState {
    Starting,
    Active,
    Draining,
    Closed,
}

/// Session metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionInfo {
    pub id: Uuid,
    pub state: SessionState,
    pub started_at: DateTime<Utc>,
    pub rows_sent: usize,
    pub rows_dropped: usize,
    pub schema_name: String,
}

/// Manages streaming session lifecycle
pub struct SessionManager {
    sessions: DashMap<Uuid, SessionInfo>,
    max_sessions: usize,
    active_count: AtomicUsize,
}

impl SessionManager {
    /// Create a new session manager
    pub fn new(max_sessions: usize) -> Self {
        Self {
            sessions: DashMap::new(),
            max_sessions,
            active_count: AtomicUsize::new(0),
        }
    }

    /// Start a new session
    pub fn start_session(&self, schema_name: String) -> Result<Uuid, String> {
        if self.active_count.load(Ordering::Relaxed) >= self.max_sessions {
            return Err(format!(
                "Maximum concurrent sessions ({}) reached",
                self.max_sessions
            ));
        }

        let id = Uuid::new_v4();
        let info = SessionInfo {
            id,
            state: SessionState::Active,
            started_at: Utc::now(),
            rows_sent: 0,
            rows_dropped: 0,
            schema_name,
        };

        self.sessions.insert(id, info);
        self.active_count.fetch_add(1, Ordering::Relaxed);
        Ok(id)
    }

    /// Record rows sent for a session
    pub fn record_send(&self, session_id: Uuid, sent: usize, dropped: usize) {
        if let Some(mut session) = self.sessions.get_mut(&session_id) {
            session.rows_sent += sent;
            session.rows_dropped += dropped;
        }
    }

    /// Transition session to draining state
    pub fn drain_session(&self, session_id: Uuid) -> bool {
        if let Some(mut session) = self.sessions.get_mut(&session_id) {
            if session.state == SessionState::Active {
                session.state = SessionState::Draining;
                return true;
            }
        }
        false
    }

    /// Close a session
    pub fn close_session(&self, session_id: Uuid) -> Option<SessionInfo> {
        if let Some((_, mut info)) = self.sessions.remove(&session_id) {
            info.state = SessionState::Closed;
            self.active_count.fetch_sub(1, Ordering::Relaxed);
            Some(info)
        } else {
            None
        }
    }

    /// Get session info
    pub fn get_session(&self, session_id: Uuid) -> Option<SessionInfo> {
        self.sessions.get(&session_id).map(|s| s.clone())
    }

    /// List all active sessions
    pub fn list_sessions(&self) -> Vec<SessionInfo> {
        self.sessions
            .iter()
            .map(|entry| entry.value().clone())
            .collect()
    }

    /// Get count of active sessions
    pub fn active_count(&self) -> usize {
        self.active_count.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_lifecycle() {
        let manager = SessionManager::new(10);

        let id = manager.start_session("test".to_string()).unwrap();
        assert_eq!(manager.active_count(), 1);

        let session = manager.get_session(id).unwrap();
        assert_eq!(session.state, SessionState::Active);

        manager.record_send(id, 100, 0);
        let session = manager.get_session(id).unwrap();
        assert_eq!(session.rows_sent, 100);

        manager.drain_session(id);
        let session = manager.get_session(id).unwrap();
        assert_eq!(session.state, SessionState::Draining);

        let closed = manager.close_session(id).unwrap();
        assert_eq!(closed.state, SessionState::Closed);
        assert_eq!(manager.active_count(), 0);
    }

    #[test]
    fn test_max_sessions() {
        let manager = SessionManager::new(2);

        manager.start_session("s1".to_string()).unwrap();
        manager.start_session("s2".to_string()).unwrap();

        let result = manager.start_session("s3".to_string());
        assert!(result.is_err());
    }
}
