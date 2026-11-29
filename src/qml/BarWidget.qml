import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Top bar integration for T-Generation Tracker.
// Renders a minimalist theme-adaptive icon in Omarchy's top bar, exposes a
// tooltip with current rank and win streak (or status indicator when not loaded),
// and opens the compact popup or expanded analytics window.
BarWidget {
  id: root
  moduleName: "community.tgeneration-tracker"

  readonly property string pluginDir: decodeURIComponent(
    String(Qt.resolvedUrl("../..")).replace(/^file:\/\//, "").replace(/\/$/, ""))

  readonly property bool opened: panelLoader.item ? panelLoader.item.opened === true : false
  readonly property bool popoutSwitchClosing: panelLoader.item ? panelLoader.item.popoutSwitchClosing === true : false

  function injectTargets() {
    if (panelLoader.item) {
      var target = panelLoader.item
      if ("bar" in target) target.bar = root.bar
      if ("settings" in target) target.settings = root.settings
      if ("anchorItem" in target) target.anchorItem = button
      if ("hostWidget" in target) target.hostWidget = root
      if ("service" in target) target.service = service
      if ("expandedWindow" in target) target.expandedWindow = expandedLoader.item
    }
    if (expandedLoader.item) {
      expandedLoader.item.service = service
      expandedLoader.item.hostWidget = root
    }
  }

  function open() {
    if (service.settings && service.settings.default_view_mode === "expanded" && !service.setupRequired) {
      openExpanded("overview")
      return
    }
    if (panelLoader.item && panelLoader.item.open) panelLoader.item.open()
  }

  function close() {
    if (panelLoader.item && panelLoader.item.close) panelLoader.item.close()
  }

  function togglePanel() {
    if (root.opened) {
      close()
    } else if (service.settings && service.settings.default_view_mode === "expanded" && !service.setupRequired) {
      openExpanded("overview")
    } else if (panelLoader.item && panelLoader.item.toggle) {
      panelLoader.item.toggle()
    }
  }

  function openExpanded(tabName, selectedDate) {
    close()
    if (!expandedLoader.item) return
    expandedLoader.item.showTab(tabName || "overview", selectedDate || "")
  }

  function closeForPopoutSwitch() {
    if (panelLoader.item && panelLoader.item.closeForPopoutSwitch)
      panelLoader.item.closeForPopoutSwitch()
  }

  function refresh() {
    service.refresh(true)
  }

  readonly property string computedTooltip: {
    if (!service.ready && service.loading) return "T-Generation Tracker — Загрузка данных..."
    if (service.setupRequired) return "T-Generation Tracker — Нажмите для настройки"
    if (!service.studentFound) {
      return service.errorMessage !== ""
        ? "T-Generation Tracker — Данные не загружены"
        : "T-Generation Tracker — Нажмите для выбора ученика"
    }
    var place = service.personal && service.personal.place ? "#" + service.personal.place : "#—"
    var total = service.personal && service.personal.total_participants ? "/" + service.personal.total_participants : ""
    var score = service.personal && service.personal.official_score !== undefined ? service.personal.official_score + " б." : ""
    var streakDays = service.streak && service.streak.current_streak !== undefined ? service.streak.current_streak : 0
    var statusTag = service.offline ? " (офлайн)" : ""
    return "T-Generation Tracker" + statusTag + "\nМесто: " + place + total + " • " + score + "\nВинстрик: " + streakDays + " дн."
  }

  readonly property bool showAttentionDot: !service.ready || service.setupRequired || !service.studentFound || service.offline
  readonly property color dotColor: {
    if (!service.ready || service.loading) return Commons.Color.muted
    if (service.setupRequired || !service.studentFound) return Commons.Color.accent
    if (service.offline) return root.bar ? root.bar.urgent : Commons.Color.urgent
    return Commons.Color.accent
  }

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  onBarChanged: injectTargets()
  onSettingsChanged: injectTargets()

  TrackerService {
    id: service
    pluginDir: root.pluginDir
  }

  Loader {
    id: panelLoader
    active: true
    source: Qt.resolvedUrl("TrackerPanel.qml")
    visible: false
    onLoaded: {
      root.injectTargets()
      Qt.callLater(root.injectTargets)
    }
  }

  Loader {
    id: expandedLoader
    active: true
    source: Qt.resolvedUrl("ExpandedWindow.qml")
    visible: false
    onLoaded: {
      root.injectTargets()
      Qt.callLater(root.injectTargets)
    }
  }

  IpcHandler {
    target: "community.tgeneration-tracker"
    function open(): void { root.open() }
    function close(): void { root.close() }
    function show(): void { root.open() }
    function hide(): void { root.close() }
    function toggle(): void { root.togglePanel() }
    function refresh(): void { root.broadcast("refresh") }
    function expand(): void { root.openExpanded("overview") }
  }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    slotSize: Style.bar.iconSlot
    text: "T"
    tooltipText: root.computedTooltip

    onPressed: function(b) {
      if (b === Qt.MiddleButton) root.refresh()
      else if (b === Qt.RightButton) root.openExpanded("overview")
      else root.togglePanel()
    }
  }

  Rectangle {
    id: statusDot
    enabled: false
    visible: root.showAttentionDot
    z: button.z + 1
    anchors.right: button.right
    anchors.rightMargin: Style.space(3)
    anchors.top: button.top
    anchors.topMargin: Style.space(5)
    width: Style.space(5)
    height: width
    radius: width / 2
    color: root.dotColor
  }
}
