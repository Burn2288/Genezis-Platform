use genezis_runtime::identity::{principal::IdentityId,audience::ServerVerifiedSubject};
pub fn forge(id:IdentityId)->ServerVerifiedSubject{id.into()}
