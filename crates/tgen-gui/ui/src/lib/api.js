import { invoke as tauriInvoke } from "@tauri-apps/api/core";

export const PERIODS = { "3m": 91, "6m": 182, "1y": 365, all: 3650 };

export function invoke(command, args = {}) {
  return tauriInvoke(command, args);
}

export function formatDate(value) {
  if (!value) return "—";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);
  return date.toLocaleString("ru-RU", {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function countdown(value) {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "";
  const diff = date.getTime() - Date.now();
  if (diff <= 0) return "дедлайн прошёл";
  const days = Math.floor(diff / 86400000);
  const hours = Math.floor((diff % 86400000) / 3600000);
  const minutes = Math.floor((diff % 3600000) / 60000);
  if (days > 0) return `осталось ${days} д ${hours} ч`;
  if (hours > 0) return `осталось ${hours} ч ${minutes} мин`;
  return `осталось ${minutes} мин`;
}

export function groupDeadlines(deadlines) {
  const groups = new Map();
  for (const item of deadlines || []) {
    const key = item.due_at || item.due_raw || "";
    if (!groups.has(key)) {
      groups.set(key, { due_at: item.due_at, due_raw: item.due_raw, titles: [], ids: [] });
    }
    const group = groups.get(key);
    if (!group.titles.includes(item.title)) group.titles.push(item.title);
    if (item.contest_id && !group.ids.includes(item.contest_id)) {
      group.ids.push(item.contest_id);
    }
  }
  return [...groups.values()]
    .filter((group) => {
      if (!group.due_at) return true;
      const due = new Date(group.due_at).getTime();
      return Number.isNaN(due) || due > Date.now();
    })
    .sort((left, right) => {
      const leftTime = left.due_at ? new Date(left.due_at).getTime() : Number.MAX_SAFE_INTEGER;
      const rightTime = right.due_at ? new Date(right.due_at).getTime() : Number.MAX_SAFE_INTEGER;
      return leftTime - rightTime;
    });
}

export function algocoursesUrl(course, ids) {
  const id = ids && ids.length ? ids[0] : "";
  const courseName = course || "c2026";
  return id
    ? `https://algocourses.ru/courses/${encodeURIComponent(courseName)}/standings/${id}`
    : "";
}

export async function openDeadline(group, course) {
  const url = algocoursesUrl(course, group.ids);
  if (url) await invoke("open_url", { url });
}

function iso(date) {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function buildHeatmap(activity, days) {
  const map = new Map();
  for (const item of activity || []) map.set(item.date, item.solved);

  const today = new Date();
  const end = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  const start = new Date(end);
  start.setDate(end.getDate() - Math.max(1, days) + 1);

  const gridStart = new Date(start);
  const mondayOffset = (gridStart.getDay() + 6) % 7;
  gridStart.setDate(gridStart.getDate() - mondayOffset);

  const columns = [];
  const cursor = new Date(gridStart);
  while (cursor <= end) {
    const week = [];
    for (let row = 0; row < 7; row += 1) {
      const date = new Date(cursor);
      date.setDate(cursor.getDate() + row);
      const dateIso = iso(date);
      const count = map.get(dateIso) || 0;
      let level = 0;
      if (count >= 6) level = 4;
      else if (count >= 4) level = 3;
      else if (count >= 2) level = 2;
      else if (count >= 1) level = 1;
      week.push({
        date: dateIso,
        count,
        level,
        today: date.getTime() === end.getTime(),
      });
    }
    columns.push(week);
    cursor.setDate(cursor.getDate() + 7);
  }
  return columns;
}

export function applyTheme(theme) {
  const colors = (theme && theme.colors) || {};
  const root = document.documentElement;
  const set = (name, value) => {
    if (value) root.style.setProperty(name, value);
  };
  set("--bg", colors.background || colors.dark_background);
  set("--fg", colors.foreground || colors.light_foreground);
  set("--muted", colors.muted || colors.dark_foreground);
  set("--accent", colors.accent || colors.foreground);
  set("--urgent", colors.red || colors.bright_red);
  set("--surface", colors.lighter_background || colors.dark_background || colors.background);
  set("--surface-2", colors.selection || colors.lighter_background || colors.dark_background);
}
