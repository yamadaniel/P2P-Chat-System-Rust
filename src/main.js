const { invoke } = window.__TAURI__.core;


let isLogin = 1;
let returnMsgEl;

async function greet() {
  // Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
  greetMsgEl.textContent = await invoke("greet", { name: greetInputEl.value });
}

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
    nameEl.textContent = userId;
  }
  loginLink.replaceWith(nameEl);
  
}


async function doLogin() {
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
    }, 1500);
  } catch (error) {
    msgEl.textContent = error;
  }
}

async function doRegister() {
  const msgEl = document.querySelector("#logged-msg");
  const userId = document.querySelector("#userId").value;
  const displayName = document.querySelector("#displayName").value;
  const password = document.querySelector("#password").value;

  try {
    await invoke("register", { userId, displayName, password });
    msgEl.textContent = "登録成功";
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
  document.querySelector("#loginBtn")?.addEventListener("click", doLogin);
  document.querySelector("#registerBtn")?.addEventListener("click", doRegister);
});