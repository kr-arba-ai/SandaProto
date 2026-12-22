//! 서버와 화면이 주고받는 메시지. 양쪽이 같은 타입을 쓰므로 형식이 어긋날 수 없다.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Editor,
    /// 할 일을 끝냈다고 표시만 할 수 있다. 신입이나 현장 담당자에게 알맞다.
    Checker,
    Viewer,
}

impl Role {
    pub fn can_edit(self) -> bool {
        matches!(self, Role::Owner | Role::Editor)
    }
    pub fn can_check(self) -> bool {
        self != Role::Viewer
    }
    /// 두 길로 권한을 받았으면 큰 쪽.
    pub fn stronger(self, o: Role) -> Role {
        let rank = |r| match r {
            Role::Owner => 3,
            Role::Editor => 2,
            Role::Checker => 1,
            Role::Viewer => 0,
        };
        if rank(o) > rank(self) { o } else { self }
    }
    pub fn label(self) -> &'static str {
        match self {
            Role::Owner => "소유자",
            Role::Editor => "편집 가능",
            Role::Checker => "체크만",
            Role::Viewer => "보기만",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    /// 로그인 아이디
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Login {
    pub id: String,
    pub password: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub user: User,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocInfo {
    pub id: String,
    pub title: String,
    /// 마지막으로 고친 때 (유닉스 초)
    pub updated: i64,
    pub updated_by: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub members: Vec<Member>,
    pub docs: Vec<DocInfo>,
}

/// 로그인한 사람이 볼 수 있는 모든 것.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Home {
    pub me: User,
    pub spaces: Vec<Space>,
    /// 작업공간 밖에서 문서 하나만 공유받은 것들
    pub shared: Vec<DocInfo>,
}

/// 문서 하나의 공유 상태.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocShare {
    pub title: String,
    pub space: String,
    /// 작업공간을 통해 이미 볼 수 있는 사람 수
    pub space_people: usize,
    /// 내가 공유를 바꿀 수 있는가. 아니면 `members` 는 비어 있다.
    pub manage: bool,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Invite {
    pub user: String,
    pub role: Role,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Text {
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Created {
    pub id: String,
}

/// 문서 내용. 이미지는 크므로 상대가 아직 모르는 것만 담는다.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Body {
    pub text: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, String>,
}

/// 함께 보고 있는 사람.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub conn: u32,
    pub user: User,
    pub cursor: Option<(f32, f32)>,
    pub selected: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ToServer {
    Edit { base: u64, body: Body },
    /// 내 커서와 고른 노드
    Here { cursor: Option<(f32, f32)>, selected: Vec<String> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ToClient {
    /// 접속 직후, 또는 서버가 기준 판을 잊었을 때
    Welcome { conn: u32, me: User, role: Role, rev: u64, body: Body },
    Doc { rev: u64, ack: bool, body: Body },
    Peers { peers: Vec<Peer> },
    /// 권한이 바뀌었거나 문서가 지워졌다. 다시 접속해 확인한다.
    Changed,
}
