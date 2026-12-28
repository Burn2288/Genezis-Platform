import { useEffect, useState } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ProfileRecordView {
  readonly profile_id: string;
  readonly subject_id: string;
  readonly tenant_id?: string;
  readonly notice_version?: string;
  readonly opt_in?: boolean;
  readonly display_name?: string | null;
  readonly bio?: string | null;
  readonly preferred_badge?: string | null;
  readonly visibility: string;
  readonly published_fields: readonly string[];
  readonly deleted: boolean;
  readonly generation: number;
  readonly version: number;
  readonly created_at?: string;
  readonly updated_at?: string;
  readonly deleted_at?: string | null;
}

export interface ProfileLookupView {
  readonly profile_id: string;
  readonly visibility: string;
  readonly generation: number;
  readonly version?: number;
  readonly published_fields: readonly string[];
  readonly fields?: object | null;
  readonly uid_active?: boolean;
}

export interface ProfilePrivacyPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly subjectId: string;
  readonly uidActive: boolean;
  readonly deleteWatermark: number;
  readonly cacheAckGeneration: number;
  readonly ownProfile: ProfileRecordView | null;
  readonly lookupResult: ProfileLookupView | null;
  readonly onCreateProfile: (p: { displayName: string; bio: string }) => void;
  readonly onUpdateProfile: (p: { displayName: string; bio: string }) => void;
  readonly onPublishProfile: (p: {
    publishedFields: readonly string[];
    visibility: "COMMUNITY" | "PUBLIC";
  }) => void;
  readonly onLookupProfile: (
    profileId: string,
    audience: "COMMUNITY" | "PUBLIC",
    expectedGeneration?: number,
  ) => void;
  readonly onWithdrawProfile: () => void;
  readonly onDeleteProfile: (reasonCode: string) => void;
}

interface ProfilePrivacyCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly uidActiveLabel: string;
  readonly uidInactiveLabel: string;
  readonly uidSeparationNote: string;
  readonly watermarkLabel: string;
  readonly cacheAckLabel: string;
  readonly noProfileBadge: string;
  readonly nameLabel: string;
  readonly bioLabel: string;
  readonly createBtn: string;
  readonly saveBtn: string;
  readonly publishHeading: string;
  readonly audienceLabel: string;
  readonly audienceCommunity: string;
  readonly audiencePublic: string;
  readonly fieldDisplayName: string;
  readonly fieldBio: string;
  readonly selectionHint: string;
  readonly publishBtn: string;
  readonly withdrawBtn: string;
  readonly deleteReasonLabel: string;
  readonly deleteBtn: string;
  readonly lookupHeading: string;
  readonly lookupBtn: string;
  readonly lookupEmpty: string;
  readonly publishedFieldsPrefix: string;
  readonly generationPrefix: string;
}

const COPY: Record<"ru" | "en", ProfilePrivacyCopy> = {
  ru: {
    heading: "Добровольный профиль и приватность",
    subtitle:
      "Операционный UID работает без профиля. Создание по умолчанию приватное (published_fields=[]); отзыв скрывает публикацию, не удаляя профиль и UID.",
    uidActiveLabel: "Операционный UID активен",
    uidInactiveLabel: "Операционный UID неактивен",
    uidSeparationNote:
      "Отзыв публикации != удаление профиля. Удаление профиля сохраняет рабочий UID и инкрементирует кэш-метку.",
    watermarkLabel: "Метка удаления",
    cacheAckLabel: "Поколение кэша",
    noProfileBadge: "Профиль не создан",
    nameLabel: "Отображаемое имя",
    bioLabel: "Краткое описание (bio)",
    createBtn: "Создать профиль (opt-in)",
    saveBtn: "Сохранить профиль (CAS)",
    publishHeading: "Публикация и отзыв видимости",
    audienceLabel: "Аудитория видимости",
    audienceCommunity: "Сообщество (COMMUNITY)",
    audiencePublic: "Публично (PUBLIC)",
    fieldDisplayName: "Публиковать отображаемое имя",
    fieldBio: "Публиковать описание (bio)",
    selectionHint: "Выберите хотя бы одно поле. Видны будут только отмеченные поля.",
    publishBtn: "Опубликовать",
    withdrawBtn: "Отозвать публикацию",
    deleteReasonLabel: "Причина удаления профиля",
    deleteBtn: "Удалить профиль",
    lookupHeading: "Проверка видимой проекции (Lookup)",
    lookupBtn: "Проверить видимость",
    lookupEmpty: "Результат проверки видимости ещё не получен.",
    publishedFieldsPrefix: "Опубликованные поля",
    generationPrefix: "поколение",
  },
  en: {
    heading: "Voluntary Profile & Privacy Controls",
    subtitle:
      "Operational UID works independently of any profile. Creation defaults to PRIVATE (published_fields=[]); withdraw hides public projection without deleting profile or UID.",
    uidActiveLabel: "Operational UID active",
    uidInactiveLabel: "Operational UID inactive",
    uidSeparationNote:
      "Withdraw != delete. Deleting the voluntary profile keeps operational UID active and advances the cache ack generation.",
    watermarkLabel: "Delete watermark",
    cacheAckLabel: "Cache ack gen",
    noProfileBadge: "No voluntary profile",
    nameLabel: "Display name",
    bioLabel: "Bio",
    createBtn: "Create profile (opt-in)",
    saveBtn: "Save profile (CAS)",
    publishHeading: "Publication & Withdrawal",
    audienceLabel: "Visibility audience",
    audienceCommunity: "Community (COMMUNITY)",
    audiencePublic: "Public (PUBLIC)",
    fieldDisplayName: "Publish display_name",
    fieldBio: "Publish bio",
    selectionHint: "Select at least one field. Only checked fields will be visible.",
    publishBtn: "Publish profile",
    withdrawBtn: "Withdraw publication",
    deleteReasonLabel: "Deletion reason code",
    deleteBtn: "Delete profile",
    lookupHeading: "Visible Projection Lookup",
    lookupBtn: "Lookup projection",
    lookupEmpty: "No visibility lookup result yet.",
    publishedFieldsPrefix: "Published fields",
    generationPrefix: "gen",
  },
};

function visibilityTone(visibility: string): StatusTone {
  const upper = visibility.toUpperCase();
  if (upper === "PUBLIC") {
    return "warn";
  }
  if (upper === "COMMUNITY") {
    return "info";
  }
  return "ok";
}

export function ProfilePrivacyPanel(props: ProfilePrivacyPanelProps) {
  const profile = props.ownProfile;
  const profileKey = JSON.stringify([
    props.subjectId, profile?.tenant_id, profile?.subject_id,
    profile?.profile_id, profile?.generation, profile?.deleted,
  ]);
  return <ProfilePrivacyForm key={profileKey} {...props} />;
}

function ProfilePrivacyForm({
  locale,
  busy,
  subjectId,
  uidActive,
  deleteWatermark,
  cacheAckGeneration,
  ownProfile,
  lookupResult,
  onCreateProfile,
  onUpdateProfile,
  onPublishProfile,
  onLookupProfile,
  onWithdrawProfile,
  onDeleteProfile,
}: ProfilePrivacyPanelProps) {
  const copy = COPY[locale];

  const [displayName, setDisplayName] = useState<string>(ownProfile?.display_name ?? "");
  const [bio, setBio] = useState<string>(ownProfile?.bio ?? "");
  const [audience, setAudience] = useState<"COMMUNITY" | "PUBLIC">("COMMUNITY");
  const [pubName, setPubName] = useState(false);
  const [pubBio, setPubBio] = useState(false);
  const [deleteReason, setDeleteReason] = useState<string>("USER_REQUESTED_DELETE");

  useEffect(() => {
    if (ownProfile) {
      setDisplayName(ownProfile.display_name ?? "");
      setBio(ownProfile.bio ?? "");
    }
  }, [ownProfile?.profile_id, ownProfile?.version]);

  const selectedFields = [
    ...(pubName ? ["display_name"] : []),
    ...(pubBio ? ["bio"] : []),
  ];

  return (
    <section
      className="card portal-card stack-md"
      data-testid="profile-privacy-panel"
      style={{ minWidth: 0, maxWidth: "100%", overflowWrap: "anywhere" }}
    >
      <div className="stack-xs">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.heading}</h2>
          <StatusBadge
            tone={uidActive ? "ok" : "danger"}
            icon={uidActive ? "✓" : "×"}
            label={uidActive ? copy.uidActiveLabel : copy.uidInactiveLabel}
            role="status"
          />
        </div>
        <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
          {copy.subtitle}
        </p>
        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
          <span className="muted" style={{ fontSize: "0.8125rem" }}>
            UID: <code>{subjectId}</code> · {copy.watermarkLabel}:{" "}
            <strong>{deleteWatermark}</strong> · {copy.cacheAckLabel}:{" "}
            <strong>{cacheAckGeneration}</strong>
          </span>
          {ownProfile ? (
            <StatusBadge
              tone={visibilityTone(ownProfile.visibility)}
              label={`${ownProfile.visibility} · v${ownProfile.version} · ${copy.generationPrefix} #${ownProfile.generation}`}
            />
          ) : (
            <StatusBadge tone="neutral" label={copy.noProfileBadge} />
          )}
        </div>
      </div>

      <div className="stack-sm">
        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.nameLabel}</span>
          <input
            type="text"
            className="field-input"
            data-testid="profile-name-input"
            value={displayName}
            disabled={busy}
            onChange={(e) => setDisplayName(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.bioLabel}</span>
          <textarea
            className="field-textarea"
            data-testid="profile-bio-input"
            rows={2}
            value={bio}
            disabled={busy}
            onChange={(e) => setBio(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="profile-create-btn"
            disabled={busy || Boolean(ownProfile && !ownProfile.deleted)}
            onClick={() =>
              onCreateProfile({
                displayName: displayName.trim() || "Member Profile",
                bio: bio.trim(),
              })
            }
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.createBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            data-testid="profile-save-btn"
            disabled={busy || !ownProfile || ownProfile.deleted}
            onClick={() =>
              onUpdateProfile({
                displayName: displayName.trim() || "Member Profile",
                bio: bio.trim(),
              })
            }
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.saveBtn}
          </button>
        </div>
      </div>

      <div className="stack-sm">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.publishHeading}</h3>
        <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.uidSeparationNote}
        </p>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.audienceLabel}</span>
          <select
            className="field-select"
            data-testid="profile-audience-select"
            value={audience}
            disabled={busy}
            onChange={(e) => {
              setAudience(e.target.value === "PUBLIC" ? "PUBLIC" : "COMMUNITY");
              setPubName(false);
              setPubBio(false);
            }}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          >
            <option value="COMMUNITY">{copy.audienceCommunity}</option>
            <option value="PUBLIC">{copy.audiencePublic}</option>
          </select>
        </label>

        <p className="muted" style={{ margin: 0 }}>{copy.selectionHint}</p>
        <div style={{ display: "flex", flexWrap: "wrap", gap: "12px" }}>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: "6px",
              minHeight: "44px",
              cursor: "pointer",
            }}
          >
            <input
              type="checkbox"
              checked={pubName}
              disabled={busy}
              onChange={(e) => setPubName(e.target.checked)}
            />
            <span style={{ fontSize: "0.875rem" }}>{copy.fieldDisplayName}</span>
          </label>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: "6px",
              minHeight: "44px",
              cursor: "pointer",
            }}
          >
            <input
              type="checkbox"
              checked={pubBio}
              disabled={busy}
              onChange={(e) => setPubBio(e.target.checked)}
            />
            <span style={{ fontSize: "0.875rem" }}>{copy.fieldBio}</span>
          </label>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="profile-publish-btn"
            disabled={busy || !ownProfile || ownProfile.deleted || selectedFields.length === 0}
            onClick={() => {
              if (!selectedFields.length) return;
              onPublishProfile({ publishedFields: selectedFields, visibility: audience });
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.publishBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            data-testid="profile-withdraw-btn"
            disabled={busy || !ownProfile || ownProfile.deleted}
            onClick={() => onWithdrawProfile()}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.withdrawBtn}
          </button>
        </div>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.deleteReasonLabel}</span>
          <input
            type="text"
            className="field-input"
            value={deleteReason}
            disabled={busy}
            onChange={(e) => setDeleteReason(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn touch-target"
            data-testid="profile-delete-btn"
            disabled={busy || !ownProfile || ownProfile.deleted}
            onClick={() =>
              onDeleteProfile(deleteReason.trim() || "USER_REQUESTED_DELETE")
            }
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.deleteBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            disabled={busy || !ownProfile}
            onClick={() => {
              if (!ownProfile) return;
              onLookupProfile(ownProfile.profile_id, audience, ownProfile.generation);
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.lookupBtn}
          </button>
        </div>
      </div>

      <div
        className="stack-xs"
        data-testid="profile-lookup-result"
        style={{
          padding: "10px",
          borderRadius: "8px",
          border: "1px solid var(--border-hairline, #CBD5E1)",
          backgroundColor: "var(--bg-subtle, #F8FAFC)",
          minWidth: 0,
          maxWidth: "100%",
          overflowWrap: "anywhere",
        }}
      >
        <h3 style={{ margin: 0, fontSize: "0.9rem" }}>{copy.lookupHeading}</h3>
        {!lookupResult ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            {copy.lookupEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ fontSize: "0.8125rem" }}>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "6px", alignItems: "center" }}>
              <code>{lookupResult.profile_id}</code>
              <StatusBadge
                tone={visibilityTone(lookupResult.visibility)}
                label={`${lookupResult.visibility} · ${copy.generationPrefix} #${lookupResult.generation}`}
              />
            </div>
            <p className="muted" style={{ margin: 0 }}>
              {copy.publishedFieldsPrefix}:{" "}
              {lookupResult.published_fields.length > 0
                ? lookupResult.published_fields.join(", ")
                : "none"}
            </p>
            {lookupResult.fields && Object.keys(lookupResult.fields).length > 0 ? (
              <ul
                style={{
                  listStyle: "none",
                  padding: 0,
                  margin: 0,
                  display: "flex",
                  flexDirection: "column",
                  gap: "2px",
                }}
              >
                {Object.entries(lookupResult.fields as Record<string, unknown>).map(([k, v]) => (
                  <li key={k}>
                    <code>{k}</code>: {String(v ?? "")}
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
        )}
      </div>
    </section>
  );
}

export default ProfilePrivacyPanel;
type PersonalPrivacyProps = Pick<
  ProfilePrivacyPanelProps,
  | "locale"
  | "busy"
  | "ownProfile"
  | "onCreateProfile"
  | "onUpdateProfile"
  | "onPublishProfile"
  | "onWithdrawProfile"
  | "onDeleteProfile"
> & { privacyOnly?: boolean; section?: string };

export function PersonalPrivacyPanel(props: PersonalPrivacyProps) {
  const { ownProfile: profile, busy, locale } = props;
  const ru = locale === "ru";
  const [name, rename] = useState(profile?.display_name ?? "");
  const [bio, describe] = useState(profile?.bio ?? "");
  const [audience, setAudience] = useState<"COMMUNITY" | "PUBLIC">("COMMUNITY");
  const [shareName, setShareName] = useState(false);
  const [shareBio, setShareBio] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const section = props.section ?? (props.privacyOnly ? "visibility" : "edit");
  useEffect(() => { if (section !== "remove") setDeleting(false); }, [section]);
  const visible = profile && profile.visibility !== "PRIVATE";
  const changed =
    name.trim() !== (profile?.display_name ?? "") || bio.trim() !== (profile?.bio ?? "");
  const nameLabel = ru ? "Отображаемое имя" : "Display name";
  const bioLabel = ru ? "О себе" : "About me";
  const community = ru ? "Участники сообщества" : "Community members";
  const everyone = ru ? "Все" : "Everyone";
  // The preview and the publish request share one allowlist of saved values.
  const selection = [
    { key: "display_name", label: nameLabel, value: profile?.display_name, checked: shareName },
    { key: "bio", label: bioLabel, value: profile?.bio, checked: shareBio },
  ].filter(field => !changed && field.checked && field.value?.trim());
  const fields = selection.map(field => field.key);
  const audienceLabel = audience === "PUBLIC" ? everyone : community;
  const published = profile && !profile.deleted && !profile.deleted_at &&
    (profile.visibility === "PUBLIC" || profile.visibility === "COMMUNITY") &&
    Array.isArray(profile.published_fields)
    ? (["display_name", "bio"] as const).filter(key =>
        profile.published_fields.includes(key) && profile[key]?.trim())
    : [];
  const shared = profile?.published_fields
    .map((field) => {
      if (field === "display_name") return nameLabel;
      if (field === "bio") return bioLabel;
      return ru ? "Значок" : "Badge";
    })
    .join(", ");

  return (
    <section hidden={!(["edit","visibility","remove"].includes(section))} className="r4-form" data-testid="profile-privacy-panel">

      <p className="r6-meta" data-testid="profile-visibility">
        {!profile
          ? ru
            ? "Профиль необязателен. После создания данные видны только вам."
            : "A profile is optional. Only you can see it until you choose to share."
          : visible
            ? `${profile.visibility === "PUBLIC" ? everyone : community} · ${shared}`
            : ru
              ? "Видно только вам"
              : "Only you can see this profile"}
      </p>
      {section === "visibility" && profile && published.length > 0 && (
        <details data-testid="profile-saved-publication" style={{ overflowWrap: "anywhere" }}>
          <summary style={{ paddingBlock: 12 }}>
            {ru ? "Моя публикация" : "My publication"}
          </summary>
          <strong>{ru ? "Аудитория" : "Audience"} · {profile.visibility === "PUBLIC" ? everyone : community}</strong>
          <dl className="stack-xs">
            {published.map(key => (
              <div key={key}>
                <dt className="text-sm">{key === "display_name" ? nameLabel : bioLabel}</dt>
                <dd dir="auto" style={{ margin: 0, whiteSpace: "pre-wrap" }}>{profile[key]}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
      {props.privacyOnly && !profile && (
        <p>{ru ? "Создайте профиль в разделе «Мои данные → Данные профиля»."
          : "Create a profile in My data → Profile details."}</p>
      )}
      {section === "edit" && (
        <>
          <label>
            {nameLabel}
            <input
              className="field-input"
              data-testid="profile-name-input"
              disabled={busy}
              maxLength={2048}
              value={name}
              onChange={(e) => rename(e.target.value)}
            />
          </label>
          <label>
            {bioLabel}
            <textarea
              className="field-input"
              data-testid="profile-bio-input"
              disabled={busy}
              rows={2}
              maxLength={2048}
              value={bio}
              onChange={(e) => describe(e.target.value)}
            />
          </label>
          {visible && changed && (
            <p className="text-sm">
              {ru
                ? "Изменения открытых полей будут видны сразу после сохранения."
                : "Changes to shared fields will be visible when you save."}
            </p>
          )}
          <button
            type="button"
            className="btn btn-primary r6-primary"
            data-testid={profile ? "profile-save-btn" : "profile-create-btn"}
            disabled={busy || !changed}
            onClick={() => {
              const save = profile ? props.onUpdateProfile : props.onCreateProfile;
              save({ displayName: name.trim(), bio: bio.trim() });
            }}
          >
            {profile
              ? ru
                ? "Сохранить"
                : "Save changes"
              : ru
                ? "Создать закрытый профиль"
                : "Create private profile"}
          </button>
        </>
      )}
      {profile && section === "visibility" && (
        <>
          <label>
            {ru ? "Кому показать" : "Share with"}
            <select
              className="field-select"
              data-testid="profile-audience-select"
              value={audience}
              disabled={busy}
              onChange={(e) => {
                setAudience(e.target.value === "PUBLIC" ? "PUBLIC" : "COMMUNITY");
                setShareName(false);
                setShareBio(false);
              }}
            >
              <option value="COMMUNITY">{community}</option>
              <option value="PUBLIC">{everyone}</option>
            </select>
          </label>
          <p className="text-sm">
            {changed
              ? ru
                ? "Перед публикацией сохраните изменения."
                : "Save your changes before sharing."
              : COPY[locale].selectionHint}
          </p>
          <label className="self-choice">
            <input
              type="checkbox"
              data-testid="profile-share-name"
              checked={shareName}
              disabled={busy || !profile.display_name}
              onChange={(e) => setShareName(e.target.checked)}
            />
            {nameLabel}
          </label>
          <label className="self-choice">
            <input
              type="checkbox"
              data-testid="profile-share-bio"
              checked={shareBio}
              disabled={busy || !profile.bio}
              onChange={(e) => setShareBio(e.target.checked)}
            />
            {bioLabel}
          </label>
          {selection.length > 0 && (
            <div
              role="region"
              aria-label={ru ? "Предпросмотр профиля" : "Profile preview"}
              aria-live="polite"
              data-testid="profile-preview"
              className="stack-sm"
              style={{
                border: "1px solid var(--border-strong)",
                borderRadius: 12,
                padding: 12,
                minWidth: 0,
                overflowWrap: "anywhere",
              }}
            >
              <strong>{ru ? "Предпросмотр" : "Preview"}</strong>
              <p className="text-sm" data-testid="profile-preview-audience">
                {ru ? "Аудитория после публикации" : "Audience after publishing"} · {audienceLabel}
              </p>
              <dl className="stack-sm" style={{ margin: 0 }}>
                {selection.map(field => (
                  <div key={field.key}>
                    <dt className="text-sm text-muted">{field.label}</dt>
                    <dd dir="auto" style={{ margin: 0, whiteSpace: "pre-wrap" }}>{field.value}</dd>
                  </div>
                ))}
              </dl>
            </div>
          )}
          <p className="text-sm" role="status" data-testid="publish-hint">
            {busy
              ? (ru ? "Дождитесь завершения запроса." : "Wait for the request to finish.")
              : changed
                ? (ru ? "Сохраните изменения и выберите поля для публикации." : "Save changes and select fields to share.")
                : !fields.length
                  ? (ru ? "Отметьте хотя бы одно поле выше. При смене аудитории выберите поля заново."
                        : "Check at least one field above. Select fields again after changing the audience.")
                  : (ru ? "Проверьте предпросмотр и нажмите «Опубликовать выбранное»."
                        : "Review the preview and choose “Share selected fields”.")}
          </p>
          <button
            type="button"
            className="btn self-action"
            data-testid="profile-publish-btn"
            disabled={busy || changed || !fields.length}
            onClick={() => {
              if (busy || changed || !fields.length) return;
              props.onPublishProfile({ publishedFields: fields, visibility: audience });
            }}
          >
            {ru ? "Опубликовать выбранное" : "Share selected fields"}
          </button>
          {visible && (
            <button
              type="button"
              className="btn btn-secondary"
              data-testid="profile-withdraw-btn"
              disabled={busy}
              onClick={props.onWithdrawProfile}
            >
              {ru ? "Скрыть профиль" : "Make private"}
            </button>
          )}
        </>
      )}
      {profile && section === "remove" && (
        <>
          <strong><bdi>{profile.display_name}</bdi></strong>
          {deleting ? (
            <>
              <p>
                {ru
                  ? "Удалить данные профиля? Аккаунт и имя пользователя сохранятся."
                  : "Delete profile details? Your account and username will stay."}
              </p>
              <button
                type="button"
                className="r4-danger"
                data-testid="profile-delete-confirm"
                disabled={busy}
                onClick={() => props.onDeleteProfile("USER_REQUESTED_DELETE")}
              >
                {ru ? "Подтвердить удаление" : "Confirm deletion"}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={busy}
                onClick={() => setDeleting(false)}
              >
                {ru ? "Отмена" : "Cancel"}
              </button>
            </>
          ) : (
            <button
              type="button"
              className="r4-danger"
              data-testid="profile-delete-btn"
              disabled={busy}
              onClick={() => setDeleting(true)}
            >
              {ru ? "Удалить профиль" : "Delete profile"}
            </button>
          )}
        </>
      )}
    </section>
  );
}
