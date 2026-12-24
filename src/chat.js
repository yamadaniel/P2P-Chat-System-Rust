"use strict";//厳格モードで実装
let currentPeer = null; // 現在接続中のピアのIDを保持する変数

/** 
 * id=your_containerに対してチャットUIを組み込む 
 **/
document.addEventListener("DOMContentLoaded", function() {//htmlの描画が終わったら、処理を実行する記述

    //文字列(html要素)を格納できる配列を定義
    var chatDom =[];
    //文字列（この場合は引数のdom）を配列の要素として格納できる関数
    var p = function(dom){
        chatDom.push(dom);
    };

    //配列の要素として一つ一つ格納していき、最後にjoin関数で結合する
    //チャットの外側部分①
    p('<div id="bms_messages_container">');

        //ヘッダー部分②
        p('<div id="bms_chat_header">');
            p('<div id="bms_chat_user_status">');
                p('<div id="bms_status_icon">●</div>')
                p('<div id="bms_chat_user_name">ユーザー</div>');
            p('</div>');
        p('</div>');
              //タイムライン部分③
        p('<div id="bms_messages">');

            
        p('</div>');

        // テキストボックス、送信ボタン④
        p('<div id="bms_send">');
            p('<textarea id="bms_send_message" maxlength="5000"></textarea>');
            p('<div id="bms_send_btn">送信</div>');
        p('</div>');

        //jQueryのappend関数を使って、your_containerの直下にhtml要素を書き加える
        document.querySelector('#your_container').insertAdjacentHTML('beforeend',chatDom.join(''));
        // UIができてから送受信の準備をする
        setupChat();
});

// ========== P2P送受信 ==========

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// 送信中に二重送信しないためのフラグ
let sending = false;

// ========== 秘匿表示 ==========

// ダミー表示中かどうか
let isDisguised = false;

const pick = (list) => list[Math.floor(Math.random() * list.length)];

// 元の文と同じ文字数のダミーを作る
function makeDecoy(text) {
    const length = [...text].length;
    const words = DECOY_WORDS.filter((word) => [...word].length === length);
    if (words.length > 0) return pick(words);

    let result = "";
    while ([...result].length < length) result += pick(DECOY_SENTENCES);
    return [...result].slice(0, length).join("");
}

// 本物とダミーを入れ替える
function toggleDisguise() {
    isDisguised = !isDisguised;
    for (const el of document.querySelectorAll(".bms_message_text")) {
        el.textContent = isDisguised ? el.dataset.decoy : el.dataset.real;
    }
}

// 吹き出しを1つ追加する
function addMessage(text, isMine) {
    const messages = document.querySelector('#bms_messages');

    const message = document.createElement("div")
    message.className = "bms_message " + (isMine ? "bms_right" : "bms_left");

    const box = document.createElement("div");
    box.className = "bms_message_box";

    const content = document.createElement("div");
    content.className = "bms_message_content";

    const textEl = document.createElement("div");
    textEl.className = "bms_message_text";
    // textContentで入れる（相手の本文をHTMLとして解釈させない）
    textEl.dataset.real = text;
    textEl.dataset.decoy = makeDecoy(text);
    textEl.textContent = isDisguised ? textEl.dataset.decoy : text;

    content.appendChild(textEl);
    box.appendChild(content);
    message.appendChild(box);
    
    const clear = document.createElement("div");
    clear.className = "bms_clear";

    messages.appendChild(message);
    messages.appendChild(clear);

    // 一番下までスクロール
    messages.scrollTop = messages.scrollHeight;

    return message;
}

// 吹き出しの下に状態を出す（空文字なら消す）
function setStatus(message, status) {
    let el = message.querySelector(".bms_message_status");
    if (!el) {
        el = document.createElement("div");
        el.className = "bms_message_status";
        message.appendChild(el);
    }
    el.textContent = status;

    const messages = document.querySelector("#bms_messages");
    messages.scrollTop = messages.scrollHeight;
    
}

// 時刻を表示用の文字にする。今日なら「14:11」、別の日なら「12/13 14:11」
function formatTime(date) {
    const time = date.toLocaleTimeString("ja-JP", {hour: "2-digit", minute: "2-digit" });
    if (date.toDateString() === new Date().toDateString()) return time;
    return`${date.getMonth() + 1}/${date.getDate()} ${time}`;
}

// 送信ボタン or Enterで呼ばれる
async function sendMessage() {
    if (sending) return;

    const textarea = document.querySelector("#bms_send_message");
    const text = textarea.value.trim();

    if (!currentPeer) {
        alert("先に相手を検索してください");
        return;
    }
    if (!text) return;

    sending = true;

    // 先に吹き出しを出し、届くまでは「送信中...」と表示する
    const sentAt = new Date();
    const message = addMessage(text, true);
    setStatus(message, "送信中...");
    textarea.value = "";

    // 全端末へ同時に送る。1台でも届けば、残りを待たずに先へ進む
    const sends = currentPeer.endpoint_ids.map(async (id) => {
        try {
            // Rustのsend_messageを呼ぶ。相手からACKが帰るまで待つ
            await invoke("send_message", {to: id, text: text});
            return id;
        } catch (e) {
            console.error("送信失敗: ", id, e);
            throw e;
        }
    });
    
    let sentTo = null; //最初に届いた端末のID
    try {
        sentTo = await Promise.any(sends);
    } catch (e) {
        // 全端末で失敗した
    }

    if(sentTo) {
        setStatus(message, formatTime(sentAt));
        try {
            await invoke("save_sent", {peerId: sentTo, text: text});
        } catch (e) {
            console.error("履歴の保存に失敗: ", e);
        }
    } else {
        setStatus(message, "送信失敗: 相手の端末に届きませんでした");
        // 送り返せるように、入力欄が空なら本文を戻す
        if (!textarea.value) textarea.value = text;
    }
    sending = false;

}

async function setupChat() {

    // Ctrl+Shift+Hで秘匿表示を切り替える
    document.addEventListener("keydown", (e) => {
        if (e.ctrlKey && e.shiftKey && e.code === "KeyH" && !e.repeat) {
            e.preventDefault();
            toggleDisguise();
        }
    });

    // 送信ボタン
    document.querySelector("#bms_send_btn").addEventListener("click", sendMessage);

    // 文字数の上限に達したら知らせる
    document.querySelector("#bms_send_message").addEventListener("input", (e) => {
        if (e.target.value.length >= e.target.maxLength) {
            document.querySelector('#search-result').textContent =
                `入力できるのは${e.target.maxLength}文字までです`;
        }
    })

    // Enterで送信、Shift+Enterで改行（日本語変換中のEnterは無視）
    document.querySelector("#bms_send_message").addEventListener("keydown", (e) => {
        if (e.key === "Enter" && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
            e.preventDefault();
            sendMessage();
        }
    });

    // Rustから "chat-message" イベントが来たら左側に表示
    await listen("chat-message", (event) => {
        // 今の相手以外のものからは、会話に混ぜずに知らせるだけにする（履歴には保存済み）
        if (!currentPeer || !currentPeer.endpoint_ids.includes(event.payload.from)) {
            document.querySelector("#search-result").textContent = "ほかの相手からメッセージが届きました";
            return;
        }
        const message = addMessage(event.payload.text, false);
        setStatus(message, formatTime(new Date()));
    })

    // 検索ボタン
    document.querySelector("#searchBtn").addEventListener("click", doSearch);

    // 検索欄でEnter→検索（日本語変換中のEnterは無視）
    document.querySelector("#searchId").addEventListener("keydown" , (e) => {
        if (e.key === "Enter" && !e.isComposing && e.keyCode !== 229) {
            e.preventDefault();
            doSearch();
        }
    });
}

async function doSearch() {
    const resultEl = document.querySelector("#search-result");
    const userId = document.querySelector("#searchId").value.trim();
    if (!userId) return;

    try {

        // 自分自身は検索対象にしない
        const myUserId = await invoke("current_user");
        if(userId === myUserId) {
            throw "自分自身とはチャットできません";
        }

        currentPeer = await invoke("get_user", {userId});
        resultEl.textContent = "見つかりました";

        // チャットのヘッダーに相手の名前と状態を出す
        document.querySelector("#bms_chat_user_name").textContent = currentPeer.display_name;
        document.querySelector("#bms_status_icon").style.color = currentPeer.online ? "limegreen" : "gray";

	// 過去の会話を並べる
	await loadHistory();

    } catch (e) {
        currentPeer = null;
        resultEl.textContent = e;

        // 前に検索した相手の表示を消す
        document.querySelector("#bms_chat_user_name").textContent = "ユーザー";
        document.querySelector("#bms_status_icon").style.color = "";
    }
}

// 今の相手との履歴を読み込み、画面を作り直す
async function loadHistory() {
	document.querySelector("#bms_messages").innerHTML = "";

	const items = await invoke("load_history", {peerIds: currentPeer.endpoint_ids});
	for (const item of items) {
		const message = addMessage(item.text, item.is_mine);
		// created_atは秒、Dateはミリ秒なので1000倍する
		setStatus(message, formatTime(new Date(item.created_at * 1000)));
	}
}
