import QtQuick
import Quickshell
import Quickshell.Io

// Shared state and background Python bridge for T-Generation Tracker.
// Always invokes python3 with -B so __pycache__ is never written inside the
// plugin directory (which would trigger Omarchy Shell hot-reloads).
Item {
  id: root
  visible: false

  property string pluginDir: ""
  readonly property string backendScript: pluginDir !== ""
    ? pluginDir + "/src/backend/main.py" : ""

  property bool loading: false
  property bool searching: false
  property bool saving: false
  property bool ready: false
  property bool setupRequired: false
  property bool studentFound: false
  property bool offline: false
  property bool fromCache: false
  property string errorMessage: ""
  property string searchError: ""
  property string updatedAtHhmm: "--:--"
  property string updatedAtIso: ""

  property var stateData: ({})
  property var personal: ({})
  property var streak: ({})
  property var heatmap: ({})
  property var tasks: []
  property var leaderboard: ({ contests: [], problems: [], rows: [] })
  property var dynamics: ({})
  property var settings: ({
    student_name: "",
    course_id: "c2026",
    filter_tag: "c2026",
    refresh_interval_minutes: 15,
    heatmap_thresholds: [1, 2, 4, 6],
    notifications_enabled: true,
    default_view_mode: "compact",
    heatmap_period: "6m"
  })
  property var meta: ({ first_run_at: "", history_start_date: "", course_name: "", courses: [], filters: [] })

  property var courses: [
    { id: "c2026", name: "Параллель C", description: "" },
    { id: "bs2026", name: "Параллель BS", description: "" },
    { id: "b2026", name: "Параллель B", description: "" },
    { id: "xs2026", name: "Параллель XS", description: "" },
    { id: "x2026", name: "Параллель X", description: "" }
  ]
  property var searchMatches: []
  property var searchFilters: []
  property int searchTotalParticipants: 0
  property var suggestions: []

  property string activePeriod: "6m"
  property string taskSortBy: "number"
  property bool taskSortDesc: false

  // Coalesce requests when a refresh is already running.
  property bool _pendingForceRefresh: false
  property string _pendingStateArgsPeriod: ""

  signal stateUpdated()
  signal searchCompleted(bool ok, string err)
  signal actionCompleted(string kind, bool ok, string message)

  function _applyState(data) {
    if (!data || typeof data !== "object") return
    root.stateData = data
    root.ready = true
    root.setupRequired = data.setup_required === true
    root.studentFound = data.student_found === true
    root.offline = data.offline === true
    root.fromCache = data.from_cache === true
    root.errorMessage = String(data.error || "")
    root.updatedAtHhmm = String(data.updated_at_hhmm || "--:--")
    root.updatedAtIso = String(data.updated_at_iso || "")
    root.settings = data.settings || root.settings
    root.meta = data.meta || root.meta
    if (root.meta && Array.isArray(root.meta.courses) && root.meta.courses.length > 0)
      root.courses = root.meta.courses
    if (data.personal) root.personal = data.personal
    if (data.streak) root.streak = data.streak
    if (data.heatmap) root.heatmap = data.heatmap
    if (Array.isArray(data.tasks)) root.tasks = data.tasks
    if (data.leaderboard) root.leaderboard = data.leaderboard
    if (data.dynamics) root.dynamics = data.dynamics
    if (Array.isArray(data.suggestions)) root.suggestions = data.suggestions
    else root.suggestions = []
    if (root.settings && root.settings.heatmap_period && root._pendingStateArgsPeriod === "")
      root.activePeriod = String(root.settings.heatmap_period)
    root.stateUpdated()
  }

  function refresh(force) {
    if (backendScript === "") return
    if (stateProc.running) {
      if (force) _pendingForceRefresh = true
      return
    }
    loading = true
    var cmd = ["python3", "-B", backendScript, "state", "--period", activePeriod, "--sort", taskSortBy]
    if (force) cmd.push("--force")
    if (taskSortDesc) cmd.push("--desc")
    stateProc.command = cmd
    stateProc.running = true
  }

  function setHeatmapPeriod(period) {
    if (!period || period === activePeriod) return
    activePeriod = period
    _pendingStateArgsPeriod = period
    updateSettings({ heatmap_period: period }, true)
  }

  function setTaskSorting(sortBy, desc) {
    taskSortBy = sortBy
    taskSortDesc = !!desc
    refresh(false)
  }

  function loadCourses(force) {
    if (backendScript === "" || coursesProc.running) return
    var cmd = ["python3", "-B", backendScript, "courses"]
    if (force) cmd.push("--force")
    coursesProc.command = cmd
    coursesProc.running = true
  }

  function searchStudent(courseId, filterTag, query, force) {
    if (backendScript === "" || searching) return
    searching = true
    searchError = ""
    searchMatches = []
    var cmd = [
      "python3", "-B", backendScript, "search",
      "--course", String(courseId || "c2026"),
      "--filter", String(filterTag || courseId || "c2026"),
      "--query", String(query || "")
    ]
    if (force) cmd.push("--force")
    searchProc.command = cmd
    searchProc.running = true
  }

  function confirmStudent(courseId, filterTag, exactName) {
    if (backendScript === "" || saving) return
    saving = true
    confirmProc.command = [
      "python3", "-B", backendScript, "confirm",
      "--course", String(courseId || "c2026"),
      "--filter", String(filterTag || courseId || "c2026"),
      "--name", String(exactName || "")
    ]
    confirmProc.running = true
  }

  function updateSettings(updates, reloadStateAfter) {
    if (backendScript === "" || settingsProc.running) return
    saving = true
    settingsProc._reloadAfter = !!reloadStateAfter
    settingsProc.command = [
      "python3", "-B", backendScript, "settings",
      "--set", JSON.stringify(updates || {})
    ]
    settingsProc.running = true
  }

  function clearCache() {
    if (backendScript === "" || clearCacheProc.running) return
    clearCacheProc.command = ["python3", "-B", backendScript, "clear-cache"]
    clearCacheProc.running = true
  }

  Process {
    id: stateProc
    running: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        root.loading = false
        try {
          var parsed = JSON.parse(text || "{}")
          root._applyState(parsed)
        } catch (e) {
          root.errorMessage = "Ошибка обработки ответа backend"
        }
        root._pendingStateArgsPeriod = ""
        if (root._pendingForceRefresh) {
          root._pendingForceRefresh = false
          Qt.callLater(function() { root.refresh(true) })
        }
      }
    }
    onExited: function(code) {
      if (code !== 0 && root.loading) {
        root.loading = false
        root.errorMessage = "Backend завершился с кодом " + code
      }
    }
  }

  Process {
    id: coursesProc
    running: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        try {
          var parsed = JSON.parse(text || "{}")
          if (parsed && Array.isArray(parsed.courses) && parsed.courses.length > 0)
            root.courses = parsed.courses
        } catch (e) {}
      }
    }
  }

  Process {
    id: searchProc
    running: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        root.searching = false
        try {
          var parsed = JSON.parse(text || "{}")
          root.searchError = String(parsed.error || "")
          root.searchMatches = Array.isArray(parsed.matches) ? parsed.matches : []
          root.searchFilters = Array.isArray(parsed.filters) ? parsed.filters : []
          root.searchTotalParticipants = Number(parsed.total_participants || 0)
          root.searchCompleted(parsed.ok === true, root.searchError)
        } catch (e) {
          root.searchError = "Ошибка разбора ответа поиска"
          root.searchCompleted(false, root.searchError)
        }
      }
    }
    onExited: function(code) {
      if (code !== 0 && root.searching) {
        root.searching = false
        root.searchError = "Ошибка поиска (код " + code + ")"
        root.searchCompleted(false, root.searchError)
      }
    }
  }

  Process {
    id: confirmProc
    running: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        root.saving = false
        try {
          var parsed = JSON.parse(text || "{}")
          root._applyState(parsed)
          root.actionCompleted("confirm", parsed.ok === true, String(parsed.error || ""))
        } catch (e) {
          root.actionCompleted("confirm", false, "Не удалось сохранить профиль")
        }
      }
    }
    onExited: function(code) {
      if (code !== 0 && root.saving) {
        root.saving = false
        root.actionCompleted("confirm", false, "Ошибка сохранения (код " + code + ")")
      }
    }
  }

  Process {
    id: settingsProc
    running: false
    property bool _reloadAfter: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        root.saving = false
        try {
          var parsed = JSON.parse(text || "{}")
          if (parsed && parsed.settings) root.settings = parsed.settings
          root.actionCompleted("settings", parsed.ok === true, "")
          if (settingsProc._reloadAfter) root.refresh(false)
        } catch (e) {
          root.actionCompleted("settings", false, "Ошибка сохранения настроек")
        }
      }
    }
    onExited: function(code) {
      if (code !== 0 && root.saving) {
        root.saving = false
        root.actionCompleted("settings", false, "Ошибка записи настроек")
      }
    }
  }

  Process {
    id: clearCacheProc
    running: false
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: {
        root.actionCompleted("clear-cache", true, "Кэш очищен")
        root.refresh(true)
      }
    }
  }

  Timer {
    id: autoRefreshTimer
    interval: Math.max(1, Number(root.settings && root.settings.refresh_interval_minutes ? root.settings.refresh_interval_minutes : 15)) * 60 * 1000
    repeat: true
    running: root.backendScript !== ""
    onTriggered: root.refresh(true)
  }

  onPluginDirChanged: {
    if (pluginDir !== "") {
      loadCourses(false)
      refresh(false)
    }
  }
}
