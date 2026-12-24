<script>
  import { onMount } from "svelte";
  import Heatmap from "./lib/Heatmap.svelte";
  import DeadlineRow from "./lib/DeadlineRow.svelte";
  import {
    PERIODS,
    applyTheme,
    groupDeadlines,
    invoke,
  } from "./lib/api.js";

  const tabs = [
    { id: "overview", label: "Обзор" },
    { id: "activity", label: "Активность" },
    { id: "deadlines", label: "Дедлайны" },
    { id: "tasks", label: "Задачи" },
    { id: "submissions", label: "Посылки" },
    { id: "leaderboard", label: "Лидеры" },
    { id: "settings", label: "Настройки" },
    { id: "auth", label: "Аккаунт" },
  ];

  let state = $state(null);
  let tab = $state("overview");
  let loading = $state(false);
  let error = $state("");
  let saveStatus = $state("");
  let updatedAt = $state("—");
  let authBusy = $state(false);
  let authMessage = $state("");
  let authForm = $state({ contest: "25010", login: "", password: "", token: "" });
  let selectedDay = $state("");
  let dayMode = $state("all");
  let dayDetails = $state([]);
  let runDetails = $state(null);
  let submitBusy = $state(false);
  let submitMessage = $state("");
  let submitForm = $state({ contest: "25010", prob_id: "", lang: "1", file: "" });

  let form = $state({
    student: "",
    course: "",
    filter: "",
    heatmap_period: "6m",
    recent_runs: 1,
    refresh_interval_minutes: 15,
    notifications_enabled: true,
    quiet_hours: "",
  });

  const config = $derived(state?.doctor?.config ?? {});
  const account = $derived(config.account ?? {});
  const ui = $derived(config.ui ?? {});

  const status = $derived(state?.status ?? {});
  const student = $derived(status.student ?? {});
  const auth = $derived(state?.auth ?? {});
  const streak = $derived(state?.activity?.streak ?? {});
  const items = $derived(state?.activity?.activity ?? []);
  const groups = $derived(groupDeadlines(state?.deadlines ?? []));
  const top = $derived(status.top ?? []);
  const tasks = $derived(state?.tasks ?? []);
  const submissions = $derived(state?.submissions ?? {});
  const runs = $derived(submissions.runs ?? []);
  const recentActivity = $derived([...items].reverse().slice(0, 30));

  const course = $derived(account.course || status.course || "c2026");
  const filter = $derived(account.filter || status.filter || course);
  const courseLine = $derived(filter && filter !== course ? `${course} / ${filter}` : course);
  const heatmapDays = $derived(PERIODS[ui.heatmap_period] || 182);
  const authRows = $derived(
    Object.entries(auth).filter(([, value]) => typeof value !== "object"),
  );

  function syncForm() {
    const current = state?.doctor?.config ?? {};
    const currentAccount = current.account ?? {};
    const currentUi = current.ui ?? {};
    const currentSync = current.sync ?? {};
    const currentNotifications = current.notifications ?? {};
    form = {
      student: currentAccount.student ?? "",
      course: currentAccount.course ?? "",
      filter: currentAccount.filter ?? "",
      heatmap_period: currentUi.heatmap_period ?? "6m",
      recent_runs: Number(currentUi.recent_runs ?? 1),
      refresh_interval_minutes: Number(currentSync.refresh_interval_minutes ?? 15),
      notifications_enabled: currentNotifications.enabled !== false,
      quiet_hours: currentNotifications.quiet_hours ?? "",
    };
  }

  async function load() {
    loading = true;
    error = "";
    try {
      state = await invoke("get_state");
      const theme = await invoke("theme");
      applyTheme(theme);
      syncForm();
      const stamp = state?.status?.fetched_at || new Date().toISOString();
      const parsed = new Date(stamp);
      updatedAt = Number.isNaN(parsed.getTime())
        ? "—"
        : parsed.toLocaleTimeString("ru-RU", {
            hour: "2-digit",
            minute: "2-digit",
          });
    } catch (cause) {
      error = String(cause);
    } finally {
      loading = false;
    }
  }

  function verdictLabel(status) {
    const labels = {
      0: "OK", 1: "CE", 2: "RTE", 3: "TL", 4: "PE", 5: "WA", 6: "CF",
      7: "Partial", 8: "Accepted", 9: "Ignored", 10: "DQ", 11: "Pending",
      12: "ML", 13: "Security", 14: "Style", 15: "Wall TL", 16: "Pending review",
      17: "Rejected", 18: "Skipped", 19: "Sync", 23: "Summoned",
      95: "Full rejudge", 96: "Running", 97: "Compiled", 98: "Compiling", 99: "Available",
    };
    return labels[status] || String(status ?? "—");
  }

  function formatRunTime(seconds) {
    if (!seconds) return "—";
    return new Date(seconds * 1000).toLocaleString("ru-RU", {
      day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit",
    });
  }

  async function showRun(run) {
    try {
      runDetails = await invoke("show_run", {
        contest: submissions.contest_id,
        runId: run.run_id,
        source: true,
      });
    } catch (cause) {
      runDetails = { error: String(cause) };
    }
  }

  async function submitSolution(yes) {
    submitBusy = true;
    submitMessage = yes ? "отправляю…" : "проверяю dry-run…";
    try {
      const response = await invoke("submit_solution", {
        contest: Number(submitForm.contest),
        probId: Number(submitForm.prob_id),
        lang: Number(submitForm.lang),
        file: submitForm.file,
        yes,
      });
      submitMessage = response.output || "ok";
      await load();
    } catch (cause) {
      submitMessage = String(cause);
    } finally {
      submitBusy = false;
    }
  }

  async function selectDay(date) {
    selectedDay = date;
    try {
      const response = await invoke("day_details", {
        date,
        inContest: dayMode === "in_contest",
      });
      dayDetails = response.tasks || [];
    } catch (cause) {
      dayDetails = [];
      error = String(cause);
    }
  }

  async function setDayMode(mode) {
    dayMode = mode;
    if (selectedDay) await selectDay(selectedDay);
  }

  function contestId() {
    const value = Number(authForm.contest);
    return Number.isInteger(value) ? value : 0;
  }

  async function login() {
    authBusy = true;
    authMessage = "выполняю вход…";
    try {
      state.auth = await invoke("auth_login", {
        contest: contestId(),
        login: authForm.login.trim(),
        password: authForm.password,
      });
      authMessage = "вход выполнен; посылки синхронизируются";
      authForm.password = "";
      await load();
    } catch (cause) {
      authMessage = String(cause);
    } finally {
      authBusy = false;
    }
  }

  async function saveApiKey() {
    authBusy = true;
    authMessage = "сохраняю API key…";
    try {
      const id = authForm.contest.trim() ? contestId() : null;
      state.auth = await invoke("auth_api_key", { contest: id, token: authForm.token });
      authMessage = "API key сохранён; посылки синхронизируются";
      authForm.token = "";
      await load();
    } catch (cause) {
      authMessage = String(cause);
    } finally {
      authBusy = false;
    }
  }

  async function logout() {
    authBusy = true;
    authMessage = "выход…";
    try {
      state.auth = await invoke("auth_logout");
      authMessage = "выход выполнен";
      await load();
    } catch (cause) {
      authMessage = String(cause);
    } finally {
      authBusy = false;
    }
  }

  async function syncRuns() {
    authBusy = true;
    authMessage = "синхронизирую посылки…";
    try {
      await invoke("sync_runs");
      authMessage = "посылки обновлены";
      await load();
    } catch (cause) {
      authMessage = String(cause);
    } finally {
      authBusy = false;
    }
  }

  async function save() {
    saveStatus = "сохраняю…";
    try {
      await invoke("save_settings", {
        settings: {
          student: form.student,
          course: form.course,
          filter: form.filter,
          heatmap_period: form.heatmap_period,
          recent_runs: Number(form.recent_runs),
          refresh_interval_minutes: Number(form.refresh_interval_minutes),
          notifications_enabled: form.notifications_enabled,
          quiet_hours: form.quiet_hours,
        },
      });
      saveStatus = "сохранено";
      await load();
    } catch (cause) {
      saveStatus = String(cause);
    }
  }

  onMount(load);
</script>

<aside class="sidebar">
  <div class="brand">
    <div class="brand-mark">T</div>
    <div class="brand-text">
      <div class="brand-title">T-GENERATION</div>
      <div class="brand-sub">TRACKER</div>
    </div>
  </div>
  <nav>
    {#each tabs as item}
      <button class:active={tab === item.id} onclick={() => (tab = item.id)}>
        {item.label}
      </button>
    {/each}
  </nav>
  <div class="sidebar-foot">
    {auth.authenticated ? `auth: ${auth.method || "ok"}` : "auth: anonymous"}
  </div>
</aside>

<main>
  <header class="topbar">
    <div>
      <div class="eyebrow">{student.name || form.student || "Профиль не выбран"}</div>
      <div class="course">{courseLine}</div>
    </div>
    <div class="actions">
      <span class="muted">обновлено {updatedAt}</span>
      <button class="primary" onclick={load} disabled={loading}>
        {loading ? "Обновляю…" : "Обновить"}
      </button>
    </div>
  </header>

  {#if error}
    <div class="error">{error}</div>
  {/if}

  {#if tab === "overview"}
    <section class="tab">
      <div class="kpis">
        <div class="card kpi">
          <span>МЕСТО</span>
          <strong>#{student.place || "—"}</strong>
          {#if student.total_participants}<small>из {student.total_participants}</small>{/if}
        </div>
        <div class="card kpi">
          <span>БАЛЛЫ</span>
          <strong>{student.score ?? "—"}</strong>
        </div>
        <div class="card kpi">
          <span>СТРИК</span>
          <strong>{streak.current ?? 0} дн.</strong>
          <small>рекорд {streak.max ?? 0} • активных {streak.active_days ?? 0}</small>
        </div>
        <div class="card kpi">
          <span>ЗАДАЧ</span>
          <strong>
            {student.total_solved ?? streak.total_solved ?? "—"}{#if student.total_problems}<span class="kpi-total"> / {student.total_problems}</span>{/if}
          </strong>
          <small>в туре {student.in_contest_solved ?? 0} • дорешка {student.upsolving_solved ?? 0}</small>
        </div>
      </div>

      <div class="card">
        <div class="card-head">
          <h2>Календарь активности</h2>
          <span class="muted">{streak.active_days ?? 0} активных дней • {streak.tracked_solved ?? streak.total_solved ?? 0} с датой</span>
        </div>
        <Heatmap activity={items} days={heatmapDays} cellSize={14} onSelect={selectDay} />
      </div>

      <div class="card">
        <div class="card-head"><h2>Ближайший дедлайн</h2></div>
        <div class="list">
          {#if groups.length}
            <DeadlineRow group={groups[0]} course={course} />
          {:else}
            <div class="muted">нет предстоящих дедлайнов</div>
          {/if}
        </div>
      </div>

      <div class="card">
        <div class="card-head"><h2>Топ-5</h2></div>
        <div class="list">
          {#each top as entry, index}
            <div class="row-item">
              <div class="left">{index + 1}. {entry.name}</div>
              <div class="right">{entry.score} • {entry.place}</div>
            </div>
          {/each}
        </div>
      </div>
    </section>
  {:else if tab === "activity"}
    <section class="tab">
      <div class="card">
        <div class="card-head">
          <h2>Активность</h2>
          <span class="muted">стрик {streak.current ?? 0} / максимум {streak.max ?? 0} • активных {streak.active_days ?? 0}</span>
        </div>
        <Heatmap activity={items} days={heatmapDays} cellSize={14} onSelect={selectDay} />
      </div>
      {#if selectedDay}
        <div class="card">
          <div class="card-head">
            <h2>{selectedDay} • {dayDetails.length} задач</h2>
            <div class="actions">
              <button class:active={dayMode === "all"} onclick={() => setDayMode("all")}>Все</button>
              <button class:active={dayMode === "in_contest"} onclick={() => setDayMode("in_contest")}>Только в туре</button>
            </div>
          </div>
          <div class="list">
            {#each dayDetails as task}
              <div class="row-item">
                <div class="left">
                  <div class="sub">{task.contest_name || "—"}</div>
                  <div class="title">{task.short}. {task.long}</div>
                </div>
                <div class="right">{task.in_contest ? "в туре" : (task.upsolved ? "дорешка" : "—")} • {task.score}</div>
              </div>
            {:else}
              <div class="muted">в этот день нет задач</div>
            {/each}
          </div>
        </div>
      {/if}
      <div class="card">
        <div class="list">
          {#each recentActivity as day}
            <div class="row-item">
              <div class="left">{day.date}</div>
              <div class="right">{day.solved} solved / {day.attempts} attempts</div>
            </div>
          {:else}
            <div class="muted">нет данных — выполни tgen sync</div>
          {/each}
        </div>
      </div>
    </section>
  {:else if tab === "deadlines"}
    <section class="tab">
      <div class="card">
        <div class="card-head"><h2>Предстоящие дедлайны</h2></div>
        <div class="list">
          {#each groups as group}
            <DeadlineRow {group} {course} />
          {:else}
            <div class="muted">нет предстоящих дедлайнов</div>
          {/each}
        </div>
      </div>
    </section>
  {:else if tab === "tasks"}
    <section class="tab">
      <div class="card">
        <div class="card-head"><h2>Задачи</h2></div>
        <div class="list">
          {#each tasks as contest}
            <div class="row-item">
              <div class="left">{contest.contest_id} • {contest.name}</div>
              <div class="right">{contest.solved ?? "?"} / {contest.total ?? contest.problems?.length ?? 0}</div>
            </div>
            {#each contest.problems ?? [] as problem}
              <div class="row-item">
                <div class="left">{problem.short}. {problem.long}</div>
                <div class="right">
                  {#if problem.in_contest}
                    решено {problem.score ?? ""}
                  {:else if problem.upsolved}
                    дорешено {problem.score ?? ""}
                  {:else}
                    —
                  {/if}
                </div>
              </div>
            {/each}
          {:else}
            <div class="muted">задачи не загружены</div>
          {/each}
        </div>
      </div>
    </section>
  {:else if tab === "submissions"}
    <section class="tab">
      <div class="card">
        <div class="card-head">
          <h2>Последние посылки {submissions.contest_id ? `• ${submissions.contest_id}` : ""}</h2>
          <span class="muted">{runs.length}</span>
        </div>
        <div class="list">
          {#each runs as run}
            <div class="row-item click" role="button" tabindex="0" onclick={() => showRun(run)} onkeydown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); showRun(run); } }}>
              <div class="left">
                <div class="title">#{run.run_id} • prob {run.prob_id}</div>
                <div class="sub">{formatRunTime(run.run_time)}</div>
              </div>
              <div class="right">{verdictLabel(run.status)} • {run.score ?? "—"}</div>
            </div>
          {:else}
            <div class="muted">посылок нет — войди через «Аккаунт»</div>
          {/each}
        </div>
      </div>

      {#if runDetails}
        <div class="card">
          <h2>Детали посылки</h2>
          {#if runDetails.error}
            <div class="error">{runDetails.error}</div>
          {:else}
            <pre>{JSON.stringify(runDetails.status, null, 2)}</pre>
            {#if runDetails.source}
              <h2>Исходник</h2>
              <pre>{runDetails.source}</pre>
            {/if}
          {/if}
        </div>
      {/if}

      <div class="card settings">
        <h2>Отправить решение</h2>
        <div class="row">
          <label>Contest<input bind:value={submitForm.contest} type="text" inputmode="numeric" /></label>
          <label>prob_id<input bind:value={submitForm.prob_id} type="text" inputmode="numeric" placeholder="1" /></label>
          <label>lang<input bind:value={submitForm.lang} type="text" inputmode="numeric" placeholder="1" /></label>
        </div>
        <label>Файл<input bind:value={submitForm.file} type="text" placeholder="/path/to/main.cpp" /></label>
        <div class="actions">
          <button onclick={() => submitSolution(false)} disabled={submitBusy}>Dry-run</button>
          <button class="primary" onclick={() => submitSolution(true)} disabled={submitBusy}>Отправить</button>
        </div>
        <p class="muted">{submitMessage}</p>
      </div>
    </section>
  {:else if tab === "leaderboard"}
    <section class="tab">
      <div class="card">
        <div class="card-head">
          <h2>Лидерборд</h2>
          <span class="muted">{status.total_participants ?? "—"} участников</span>
        </div>
        <div class="list">
          {#each top as entry}
            <div class="row-item">
              <div class="left">{entry.place}. {entry.name}</div>
              <div class="right">{entry.score}</div>
            </div>
          {:else}
            <div class="muted">нет данных</div>
          {/each}
        </div>
      </div>
    </section>
  {:else if tab === "settings"}
    <section class="tab">
      <div class="card settings">
        <h2>Настройки</h2>
        <p class="muted">Профиль, параллель и параметры интерфейса. Сохраняется в ~/.config/tgen/config.toml.</p>

        <label>
          ФИО ученика
          <input bind:value={form.student} type="text" placeholder="Иванов Иван" />
        </label>

        <div class="row">
          <label>
            Параллель
            <input bind:value={form.course} type="text" placeholder="c2026" />
          </label>
          <label>
            Фильтр
            <input bind:value={form.filter} type="text" placeholder="c2026" />
          </label>
        </div>
        <p class="hint">Параллель — курс в algocourses. Фильтр — префикс группы в таблице.</p>

        <label>
          Период календаря
          <select bind:value={form.heatmap_period}>
            <option value="3m">3 месяца</option>
            <option value="6m">6 месяцев</option>
            <option value="1y">1 год</option>
            <option value="all">Всё время</option>
          </select>
        </label>

        <div class="row">
          <label>
            Последних посылок
            <select bind:value={form.recent_runs}>
              <option value={1}>1</option>
              <option value={3}>3</option>
              <option value={5}>5</option>
            </select>
          </label>
          <label>
            Обновление, минут
            <select bind:value={form.refresh_interval_minutes}>
              <option value={5}>5</option>
              <option value={15}>15</option>
              <option value={30}>30</option>
            </select>
          </label>
        </div>

        <label class="check">
          <input bind:checked={form.notifications_enabled} type="checkbox" />
          Уведомления о дедлайнах
        </label>
        <p class="hint">Daemon отправляет notify-send за 24 ч, 3 ч и 30 мин.</p>

        <label>
          Тихие часы
          <input bind:value={form.quiet_hours} type="text" placeholder="23:00-08:00" />
        </label>
        <p class="hint">В это время уведомления не отправляются. Пусто — выключено.</p>

        <div class="actions">
          <button class="primary" onclick={save}>Сохранить</button>
          <span class="muted">{saveStatus}</span>
        </div>
      </div>
    </section>
  {:else if tab === "auth"}
    <section class="tab">
      <div class="card">
        <div class="card-head"><h2>Аккаунт</h2></div>
        <div class="list">
          {#each authRows as [key, value]}
            <div class="row-item">
              <div class="left">{key}</div>
              <div class="right">{String(value)}</div>
            </div>
          {/each}
        </div>
      </div>
      <div class="card settings auth-form">
        <h2>Вход через ejudge</h2>
        <p class="muted">Пароль не пишется в БД или config: сессия хранится в OS keyring. После входа запускается sync, и стрик/календарь считаются по реальному времени посылок.</p>
        <div class="row">
          <label>
            Contest ID
            <input bind:value={authForm.contest} type="text" inputmode="numeric" placeholder="25010" />
          </label>
          <label>
            Логин
            <input bind:value={authForm.login} type="text" autocomplete="username" placeholder="ejudge login" />
          </label>
        </div>
        <label>
          Пароль
          <input bind:value={authForm.password} type="password" autocomplete="current-password" placeholder="••••••••" />
        </label>
        <div class="actions">
          <button class="primary" onclick={login} disabled={authBusy}>
            {authBusy ? "Вхожу…" : "Войти"}
          </button>
          <button onclick={logout} disabled={authBusy}>Выйти</button>
          <button onclick={syncRuns} disabled={authBusy}>Синхронизировать посылки</button>
        </div>
      </div>

      <div class="card settings auth-form">
        <h2>API key</h2>
        <p class="muted">Альтернатива паролю. Ключ сохраняется в OS keyring; contest можно оставить пустым для generic-ключа.</p>
        <label>
          Токен
          <input bind:value={authForm.token} type="password" autocomplete="off" placeholder="AQAA…" />
        </label>
        <button onclick={saveApiKey} disabled={authBusy}>Сохранить API key</button>
        <p class="muted">{authMessage}</p>
      </div>
    </section>
  {/if}
</main>
