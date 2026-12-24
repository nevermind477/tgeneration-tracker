import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons

// Thin client for tgen-daemon. No HTTP, no Python, no secrets here.
Item {
  id: root
  visible: false

  readonly property string socketPath: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/tgen/daemon.sock"
  readonly property string dataHome: Quickshell.env("XDG_DATA_HOME")
    || ((Quickshell.env("HOME") || "") + "/.local/share")
  readonly property string tgenBin: dataHome + "/tgen/bin/tgen"

  property bool ready: false
  property bool loading: true
  property bool daemonConnected: false
  property string error: ""
  property string lastUpdated: "--:--"

  property var stateData: ({})
  property var account: ({})
  property var personal: ({})
  property var tasks: []
  property var leaderboard: []
  property var streak: ({})
  property var activity: []
  property var heatmap: ({ weeks: [] })
  property var heatmaps: ({})
  property string heatmapPeriod: "6m"
  property int clockTick: 0
  property var settings: ({})
  property var notifications: ({})
  property var sync: ({})
  property var deadlines: []
  property var recentRuns: []
  property string selectedDay: ""
  property string dayMode: "all"
  property var dayDetails: []

  readonly property bool authenticated: account.authenticated === true
  readonly property string heatmapPeriodLabel: heatmapPeriod === "3m" ? "3 МЕСЯЦА"
    : heatmapPeriod === "1y" ? "1 ГОД"
    : heatmapPeriod === "all" ? "ВСЯ ИСТОРИЯ" : "6 МЕСЯЦЕВ"
  readonly property var heatmapWeeks: {
    var data = heatmaps[heatmapPeriod]
    return data && data.weeks ? data.weeks : (heatmap.weeks || [])
  }
  readonly property string authMethod: String(account.auth_method || "anonymous")
  readonly property string studentName: String(account.student || "")
  readonly property string course: String(account.course || "c2026")
  readonly property string filter: String(account.filter || course)

  readonly property var nextDeadline: deadlines.length > 0 ? deadlines[0] : null

  signal stateUpdated()

  function selectDay(date) {
    selectedDay = date
    loading = true
    send({ type: "day_details", date: date, in_contest: dayMode === "in_contest" })
  }

  function setDayMode(mode) {
    dayMode = mode
    if (selectedDay !== "") selectDay(selectedDay)
  }

  function refresh() {
    loading = true
    send({ type: "refresh" })
  }

  function reload() {
    send({ type: "state" })
  }

  function login(contest, login, password) {
    loading = true
    send({ type: "auth_login", contest: Number(contest), login: login, password: password })
  }

  function saveApiKey(contest, token) {
    loading = true
    send({ type: "auth_api_key", contest: contest ? Number(contest) : null, token: token })
  }

  function logout() {
    loading = true
    send({ type: "auth_logout" })
  }

  function syncRuns() {
    loading = true
    send({ type: "sync" })
  }

  function updateSettings(updates) {
    if (updates && updates.heatmap_period)
      heatmapPeriod = String(updates.heatmap_period)
    send({ type: "settings", updates: updates || ({}) })
  }

  function countdown(value) {
    if (clockTick < 0) return ""
    if (!value) return ""
    var date = new Date(value)
    if (isNaN(date.getTime())) return ""
    var diff = date.getTime() - Date.now()
    if (diff <= 0) return "дедлайн прошёл"
    var days = Math.floor(diff / 86400000)
    var hours = Math.floor((diff % 86400000) / 3600000)
    var minutes = Math.floor((diff % 3600000) / 60000)
    if (days > 0) return "осталось " + days + " д " + hours + " ч"
    if (hours > 0) return "осталось " + hours + " ч " + minutes + " мин"
    return "осталось " + minutes + " мин"
  }

  function send(message) {
    if (!socket.connected) {
      error = "daemon не запущен"
      loading = false
      return
    }
    socket.write(JSON.stringify(message) + "\n")
  }

  function receive(data) {
    try {
      var message = JSON.parse(data)
      if (message.type === "day_details") {
        dayDetails = message.tasks || []
        loading = false
        error = ""
        return
      }
      if (message.type === "hello") {
        daemonConnected = true
        send({ type: "state" })
        return
      }
      if (message.type === "state") {
        applyState(message)
        return
      }
      if (message.type === "error") {
        error = String(message.message || "daemon error")
        loading = false
        return
      }
      if (message.type === "bye") {
        daemonConnected = false
        error = "daemon остановлен"
        loading = false
        return
      }
    } catch (e) {
      error = "Некорректный ответ daemon"
      loading = false
    }
  }

  function applyState(message) {
    stateData = message
    account = message.account || ({})
    personal = message.personal || ({})
    tasks = message.tasks || []
    leaderboard = message.leaderboard || []
    streak = message.streak || ({})
    activity = message.activity || []
    heatmap = message.heatmap || ({ weeks: [] })
    heatmaps = message.heatmaps || ({})
    settings = message.ui || ({})
    notifications = message.notifications || ({})
    sync = message.sync || ({})
    heatmapPeriod = String(settings.heatmap_period || "6m")
    deadlines = message.deadlines || []
    recentRuns = message.recent_runs || []
    ready = true
    loading = false
    error = ""
    var generated = String(message.data_updated_at || message.generated_at || "")
    if (generated !== "") {
      var date = new Date(generated)
      lastUpdated = isNaN(date.getTime()) ? "--:--" : Qt.formatTime(date, "HH:mm")
    }
    stateUpdated()
  }

  function algocoursesUrl(contestIds) {
    if (!contestIds || contestIds.length === 0) return ""
    return "https://algocourses.ru/courses/" + course + "/standings/" + contestIds[0]
  }

  function formatDeadline(value) {
    if (!value) return "—"
    var date = new Date(value)
    return isNaN(date.getTime()) ? String(value) : Qt.formatDateTime(date, "dd.MM HH:mm")
  }

  function isDeadlineUrgent(deadline) {
    if (!deadline || !deadline.due_at) return false
    var date = new Date(deadline.due_at)
    if (isNaN(date.getTime())) return false
    return date.getTime() - Date.now() < 24 * 60 * 60 * 1000
  }

  function verdictColor(verdict) {
    var value = String(verdict || "")
    if (value === "OK" || value === "Accepted") return Color.accent
    if (value === "WA" || value === "TL" || value === "ML" || value === "RTE" || value === "CE")
      return Color.urgent
    if (value === "Partial") return Color.muted
    return Color.muted
  }

  Socket {
    id: socket
    path: root.socketPath
    connected: true
    parser: SplitParser {
      onRead: data => root.receive(data)
    }
    onConnectedChanged: {
      root.daemonConnected = connected
      if (connected) {
        root.error = ""
        root.send({ type: "state" })
      } else {
        root.error = "daemon недоступен"
        root.loading = false
      }
    }
    onError: {
      root.daemonConnected = false
      root.error = "daemon недоступен"
      root.loading = false
    }
  }

  // Best-effort autostart when `tgen` is in PATH. If it is not installed yet,
  // the panel shows an error and the user can install the backend.
  Process {
    id: ensureProcess
    command: [
      "sh", "-lc",
      "if [ -x \"$1\" ]; then \"$1\" daemon ensure >/dev/null 2>&1; " +
      "elif command -v tgen >/dev/null 2>&1; then tgen daemon ensure >/dev/null 2>&1; fi",
      "sh", root.tgenBin
    ]
    running: false
    Component.onCompleted: running = true
  }

  Timer {
    interval: 3000
    repeat: true
    running: !socket.connected
    onTriggered: {
      socket.connected = false
      socket.connected = true
    }
  }

  Timer {
    interval: 60000
    repeat: true
    running: root.ready
    onTriggered: root.reload()
  }

  Timer {
    interval: 60000
    repeat: true
    running: true
    onTriggered: root.clockTick++
  }
}
