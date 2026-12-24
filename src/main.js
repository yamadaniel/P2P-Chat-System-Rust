const { invoke } = window.__TAURI__.core;

async function checkLogin() {
  const loginLink = document.querySelector("#loginURL");
  if (!loginLink) return;

  const userId = await invoke("current_user");
  if (!userId) return;

  const nameEl = document.createElement("p");
  nameEl.id = "loginName";

  try {
    const me = await invoke("get_user", { userId });
    nameEl.textContent = me.display_name;
  } catch (error) {
    if (!(await invoke("current_user"))) return;
    nameEl.textContent = userId;
  }
  loginLink.replaceWith(nameEl);
  
}


async function doLogin() {
  const loginBtn = document.querySelector("#loginBtn");
  if (loginBtn.disabled) return; // 二重送信防止
  const msgEl = document.querySelector("#logged-msg");
  const msgEl2 = document.querySelector("#logged-msg-aft");
  const userId = document.querySelector("#userId").value;
  const password = document.querySelector("#password").value;

  try {
    await invoke("login", {userId, password});
    msgEl.textContent = "ログイン成功";
    msgEl2.textContent = "1秒後に自動で遷移します...";
    document.querySelector("#loginBtn").disabled = true;
    setTimeout(() => {
      location.href = "index.html";
    }, 1500); // 実際は1.5sだが便宜上1sと表示
  } catch (error) {
    msgEl.textContent = error;
  }
}

async function doRegister() {
  const registerBtn = document.querySelector("#registerBtn");
  if (registerBtn.disabled) return; // 二重送信防止
  const msgEl = document.querySelector("#logged-msg");
  const msgEl2 = document.querySelector("#logged-msg-aft");
  const userId = document.querySelector("#userId").value;
  const displayName = document.querySelector("#displayName").value;
  const password = document.querySelector("#password").value;

  try {
    await invoke("register", { userId, displayName, password });
    msgEl.textContent = "登録成功";
    msgEl2.textContent = "1秒後に自動で遷移します..."
    document.querySelector("#registerBtn").disabled = true;
    setTimeout(() => {
      location.href = "login.html";
    }, 1500); // 実際は1.5sだが便宜上1sと表示
  } catch (error) {
    msgEl.textContent = error;
  }
}
/*
document.addEventListener("DOMContentLoaded", () => {
  document.querySelector("#loginBtn").addEventListener("click", checkLogin);
  returnMsgEl = document.querySelector("#logged-msg");

})

*/

document.addEventListener('DOMContentLoaded',() => {
  checkLogin();
  setupSettings();
  setupAppSettings();
  document.querySelector("#loginBtn")?.addEventListener("click", doLogin);
  setupLoginKeys();
  document.querySelector("#registerBtn")?.addEventListener("click", doRegister);
  setupRegisterKeys();
});



// ログイン画面: ユーザーIDでEnter→パスワードへ移動、パスワードでEnter→ログイン
function setupLoginKeys() {
  const userIdEl = document.querySelector("#userId");
  const passwordEl = document.querySelector("#password");
  if (!userIdEl || !passwordEl || !document.querySelector("#loginBtn")) return;

  userIdEl.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing) return; // IME変換確定のEnterは無視
    e.preventDefault();
    passwordEl.focus();
  });

  passwordEl.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing) return;
    e.preventDefault();
    doLogin();
  });
}

// 登録画面: 表示名でEnter→パスワードへ移動、パスワードでEnter→ユーザーIDへ移動、ユーザーIDでEnter→登録
function setupRegisterKeys() {
  const userIdEl = document.querySelector("#userId");
  const displayNameEl = document.querySelector("#displayName");
  const passwordEl = document.querySelector("#password");
  if (!userIdEl || !displayNameEl || !passwordEl || !document.querySelector("#registerBtn")) return;

  // 表示名でEnter → パスワードへ
  displayNameEl.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing) return;
    e.preventDefault();
    passwordEl.focus();
  });

  // パスワードでEnter →　ユーザーIDへ
  passwordEl.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing) return;
    e.preventDefault();
    userIdEl.focus();
  });
  
  // ユーザーIDでEnter →　登録実行
  userIdEl.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || e.isComposing) return;
    e.preventDefault();
    doRegister();
  }); 
}

async function setupSettings() {
  const idEl = document.querySelector("#settingsUserId");
  if (!idEl) return;

  const userId = await invoke("current_user");
  const logoutBtn = document.querySelector("#logoutBtn");

  if (!userId) {
    logoutBtn.disabled = true;
    return;
  }

  idEl.textContent = userId;
  logoutBtn.addEventListener("click", doLogout);
}

// アプリ設定: 保存済みの値を表示し、「適用する」で保存する
async function setupAppSettings() {
  const residentEl = document.querySelector("#residentToggle");
  if (!residentEl) return;

  const settings = await invoke("get_settings");
  residentEl.checked = settings.resident;
  const autostartEl = document.querySelector("#autostartToggle");
  autostartEl.checked = settings.autostart;
  document.querySelector("#appVersion").textContent = await window.__TAURI__.app.getVersion();

  document.querySelector("#applyBtn").addEventListener("click", async () => {
    const msgEl = document.querySelector("#settings-msg");
    try {
      await invoke("save_settings", {
        settings: { resident: residentEl.checked, autostart: autostartEl.checked},
      });
      msgEl.textContent = "設定を保存しました";
    } catch (error) {
      msgEl.textContent = error;
    }
  });
}

async function doLogout() {
  await invoke("logout");}
  location.href= "index.html";
}