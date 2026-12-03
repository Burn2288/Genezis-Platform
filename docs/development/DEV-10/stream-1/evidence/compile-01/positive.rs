use genezis_runtime::identity::principal::{IdentityId, IdentityEpoch, IdentityState};
pub fn metadata() { let id=IdentityId::parse_selector("client-selector".to_owned()).unwrap();assert_eq!(id.as_str(),"client-selector");let _=IdentityEpoch::parse_selector("1e100000").unwrap();let _=IdentityState::Established; }
