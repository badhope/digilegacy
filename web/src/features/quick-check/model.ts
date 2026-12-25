export type PresenceAnswer = "clear" | "vague" | "none";
export type CredentialAnswer = "family" | "self" | "none";
export type ContactAnswer = "clear" | "vague" | "none";
export type DrillAnswer = "done" | "not_yet";

export interface QuickAnswers {
  holder: string;
  executorName: string;
  executorContact: string;
  accounts: PresenceAnswer;
  finance: PresenceAnswer;
  memories: PresenceAnswer;
  credential: CredentialAnswer;
  emergencyContact: ContactAnswer;
  drill: DrillAnswer;
}

export interface QuickFinding {
  id: string;
  title: string;
  detail: string;
  action: string;
  lost: number;
}

export interface QuickReport {
  score: number;
  grade: "ready" | "steady" | "needs_work";
  gradeLabel: string;
  summary: string;
  findings: QuickFinding[];
  todayActions: string[];
}

export const EMPTY_QUICK_ANSWERS: QuickAnswers = {
  holder: "",
  executorName: "",
  executorContact: "",
  accounts: "vague",
  finance: "vague",
  memories: "vague",
  credential: "self",
  emergencyContact: "vague",
  drill: "not_yet",
};

function presenceLost(value: PresenceAnswer, full: number): number {
  if (value === "clear") return 0;
  if (value === "vague") return Math.round(full * 0.55);
  return full;
}

function presenceAction(what: string, value: PresenceAnswer): string {
  if (value === "clear") return "";
  if (value === "vague") {
    return `把「${what}」写进交接清单：有哪些、在哪个平台、家人第一步去哪找。`;
  }
  return `今天先确认「${what}」有没有、在哪；哪怕只写下“找谁问、去哪个 App 看”，也比空白强。`;
}

export function evaluateQuickCheck(answers: QuickAnswers): QuickReport {
  const holder = answers.holder.trim();
  const executorName = answers.executorName.trim();
  const executorContact = answers.executorContact.trim();
  const findings: QuickFinding[] = [];

  if (!holder) {
    findings.push({
      id: "holder",
      title: "还没写清这是谁家的安排",
      detail: "家人打开交接包时，第一眼不知道这是谁、要办谁的事。",
      action: "填上爸妈的称呼或姓名（例如：林建国），让家人一眼能确认。",
      lost: 10,
    });
  }

  const executorLost = !executorName && !executorContact ? 15 : !executorName || !executorContact ? 8 : 0;
  if (executorLost > 0) {
    findings.push({
      id: "executor",
      title: "第一联系人还不够完整",
      detail: !executorName
        ? "出事时家人不知道先找谁，容易在群里来回问。"
        : "只有名字没有联系方式，关键时刻仍然找不到人。",
      action: "写下主要执行人的姓名和邮箱或手机号，并提前告诉家人“出事先找他/她”。",
      lost: executorLost,
    });
  }

  const accountLost = presenceLost(answers.accounts, 15);
  if (accountLost > 0) {
    findings.push({
      id: "accounts",
      title: "手机号 / 微信 / 支付宝还没交接清楚",
      detail:
        answers.accounts === "vague"
          ? "家人大概知道有这些账号，但没有写清平台、余额和第一步怎么处理。"
          : "家人可能完全不知道这些账号的存在；手机号往往还是银行卡、微信、支付宝的总入口。",
      action: presenceAction("手机号、微信与支付宝", answers.accounts),
      lost: accountLost,
    });
  }

  const financeLost = presenceLost(answers.finance, 15);
  if (financeLost > 0) {
    findings.push({
      id: "finance",
      title: "存款 / 存单 / 社保还没交接清楚",
      detail:
        answers.finance === "vague"
          ? "家人知道有存款或社保，但不知道在哪家银行、带什么材料。"
          : "钱和社保的线索断了，家人可能要一家家银行、一个个窗口去问。",
      action: presenceAction("银行存款、存单与社保公积金", answers.finance),
      lost: financeLost,
    });
  }

  const memoriesLost = presenceLost(answers.memories, 10);
  if (memoriesLost > 0) {
    findings.push({
      id: "memories",
      title: "照片 / 聊天记录 / 云盘没人知道在哪",
      detail: "这些不是钱，但往往是家人最想留住的东西；账号被回收或手机锁住就再也打不开。",
      action: presenceAction("手机相册、聊天记录与云盘", answers.memories),
      lost: memoriesLost,
    });
  }

  const credentialLost = answers.credential === "family" ? 0 : answers.credential === "self" ? 12 : 20;
  if (credentialLost > 0) {
    findings.push({
      id: "credential",
      title: "凭证位置只有持有人自己知道",
      detail:
        answers.credential === "self"
          ? "密码、存单或旧手机放在哪，只有爸妈自己清楚；出事时家人找不到入口。"
          : "凭证位置完全没整理，家人可能连从哪下手都不知道。",
      action: "只记“东西放在哪、找谁要”，不要把密码本身写进交接包；今天先告诉一位信任的家人。",
      lost: credentialLost,
    });
  }

  const contactLost = answers.emergencyContact === "clear" ? 0 : answers.emergencyContact === "vague" ? 6 : 10;
  if (contactLost > 0) {
    findings.push({
      id: "emergency",
      title: "家人不知道先找谁、怎么分工",
      detail: "没有明确的第一联系人和分工，出事时容易所有人都在问、没人动手。",
      action: "和家人约定：第一联系人是谁、谁负责证件和银行、谁负责联系亲友，并写下来。",
      lost: contactLost,
    });
  }

  const drillLost = answers.drill === "done" ? 0 : 5;
  if (drillLost > 0) {
    findings.push({
      id: "drill",
      title: "还没有一起走过一遍流程",
      detail: "纸上有清单不等于家人会用；没演练过，真到那天还是会卡住。",
      action: "把这份清单发给家人，约 10 分钟电话，让对方说出“第一步做什么、带什么材料”。",
      lost: drillLost,
    });
  }

  findings.sort((a, b) => b.lost - a.lost || a.id.localeCompare(b.id));
  const score = Math.max(0, Math.min(100, 100 - findings.reduce((sum, item) => sum + item.lost, 0)));
  const grade: QuickReport["grade"] = score >= 85 ? "ready" : score >= 60 ? "steady" : "needs_work";
  const gradeLabel = grade === "ready" ? "交接就绪" : grade === "steady" ? "基本稳妥" : "需要尽快补";
  const summary =
    grade === "ready"
      ? "关键线索已经接上了。把剩下的小缺口补完，再让家人演练一次。"
      : grade === "steady"
        ? "已经有一些准备，但关键时刻家人仍可能卡在某一两步。先补最危险的三项。"
        : "风险偏高：如果今天出事，家人很可能不知道从哪下手。先做下面三件事。";

  const todayActions = findings.slice(0, 3).map((item) => item.action);
  for (const fallback of [
    "把这份交接卡发给主要执行人，约定一次 10 分钟的电话核对。",
    "把重要凭证的位置写进清单，只写“在哪里、找谁”，不写密码本身。",
    "把第一联系人、证件和材料放在哪里，告诉家里至少两个人。",
  ]) {
    if (todayActions.length >= 3) break;
    if (!todayActions.includes(fallback)) todayActions.push(fallback);
  }

  return {
    score,
    grade,
    gradeLabel,
    summary,
    findings: findings.slice(0, 3),
    todayActions,
  };
}

export function presenceLabel(value: PresenceAnswer): string {
  if (value === "clear") return "已写清楚";
  if (value === "vague") return "知道但没写下来";
  return "没有 / 不确定";
}

export function credentialLabel(value: CredentialAnswer): string {
  if (value === "family") return "家人知道去哪找";
  if (value === "self") return "只有持有人自己知道";
  return "没人知道 / 没整理";
}

export function contactLabel(value: ContactAnswer): string {
  if (value === "clear") return "有明确第一联系人";
  if (value === "vague") return "大概知道但没写下来";
  return "不知道 / 没约定";
}

export function drillLabel(value: DrillAnswer): string {
  return value === "done" ? "一起走过一遍" : "还没有演练";
}