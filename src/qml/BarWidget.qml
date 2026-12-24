import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Omarchy bar widget for tgen-daemon. Thin client only.
BarWidget {
  id: root
  moduleName: "community.tgeneration-tracker"

  readonly property bool opened: panelLoader.item ? panelLoader.item.opened === true : false
  property alias buttonItem: button

  readonly property var nextDeadline: service.nextDeadline
  readonly property string computedTooltip: {
    if (service.error !== "" && !service.ready) return "T-Generation Tracker\n" + service.error
    if (!service.ready) return "T-Generation Tracker — подключение к daemon..."
    var place = service.personal && service.personal.place ? "#" + service.personal.place : "#—"
    var total = service.personal && service.personal.total_participants
      ? "/" + service.personal.total_participants : ""
    var score = service.personal && service.personal.score !== undefined
      ? service.personal.score + " б." : ""
    var streakDays = service.streak && service.streak.current !== undefined
      ? service.streak.current : 0
    var streakMax = service.streak && service.streak.max !== undefined
      ? service.streak.max : 0
    var activeDays = service.streak && service.streak.active_days !== undefined
      ? service.streak.active_days : 0
    var deadline = ""
    if (nextDeadline) {
      deadline = "\nДедлайн: " + service.formatDeadline(nextDeadline.due_at)
        + " • " + nextDeadline.title
    }
    var method = service.authenticated ? "" : "\nВход: " + service.authMethod
    return "T-Generation Tracker\nМесто: " + place + total + " • " + score
      + "\nВинстрик: " + streakDays + " дн. • рекорд " + streakMax
      + " • активных " + activeDays + deadline + method
  }

  implicitWidth: Style.bar.iconSlot
  implicitHeight: Style.bar.iconSlot

  function injectTargets() {
    if (panelLoader.item) {
      panelLoader.item.bar = root.bar
      panelLoader.item.anchorItem = button
      panelLoader.item.hostWidget = root
      panelLoader.item.service = service
      panelLoader.item.expandedWindow = expandedLoader.item
    }
    if (expandedLoader.item) {
      expandedLoader.item.service = service
      expandedLoader.item.hostWidget = root
    }
  }

  onBarChanged: injectTargets()
  onSettingsChanged: injectTargets()


  function open() {
    if (expandedLoader.item && expandedLoader.item.close) expandedLoader.item.close()
    if (panelLoader.item && panelLoader.item.open) panelLoader.item.open()
  }

  function close() {
    if (panelLoader.item && panelLoader.item.close) panelLoader.item.close()
  }

  function togglePanel() {
    if (root.opened) close()
    else if (panelLoader.item && panelLoader.item.toggle) panelLoader.item.toggle()
  }

  function openExpanded(tabName) {
    close()
    if (expandedLoader.item) expandedLoader.item.showTab(tabName || "overview")
  }

  function refresh() {
    service.refresh()
  }

  TrackerService {
    id: service
  }

  Loader {
    id: panelLoader
    active: true
    source: Qt.resolvedUrl("Panel.qml")
    visible: false
    onLoaded: {
      root.injectTargets()
      Qt.callLater(root.injectTargets)
    }
  }

  Loader {
    id: expandedLoader
    active: true
    source: Qt.resolvedUrl("Dashboard.qml")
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
    function refresh(): void { root.refresh() }
    function expand(): void { root.openExpanded("overview") }
    function activity(): void { root.openExpanded("activity") }
    function settings(): void { root.openExpanded("settings") }
    function account(): void { root.openExpanded("account") }
    function fullscreen(): void {
      if (expandedLoader.item) {
        if (!expandedLoader.item.open) root.openExpanded("overview")
        expandedLoader.item.toggleFullscreen()
      }
    }
    function deadlines(): void { root.openExpanded("deadlines") }
    function tasks(): void { root.openExpanded("tasks") }
    function leaderboard(): void { root.openExpanded("leaderboard") }
  }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    slotSize: Style.bar.iconSlot
    // Empty component lets our Canvas shield+T icon align cleanly with the bar.
    iconComponent: emptyIcon
    tooltipText: root.computedTooltip

    Component { id: emptyIcon; Item {} }

    Canvas {
      id: tShieldIcon
      readonly property real iconDim: Math.max(14, Math.min(Style.bar.iconCanvas, button.height - 6))
      width: iconDim
      height: iconDim
      anchors.horizontalCenter: parent.horizontalCenter
      y: Math.round((parent.height - height) / 2) + Style.space(1)
      scale: button.pressScale
      antialiasing: true
      readonly property color fg: button.active && button.useActiveColor
        ? button.activeColor : Color.foreground
      readonly property real iconOpacity: 1.0
      onFgChanged: requestPaint()
      onIconOpacityChanged: requestPaint()
      onWidthChanged: requestPaint()
      onHeightChanged: requestPaint()
      Component.onCompleted: requestPaint()
      onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        ctx.clearRect(0, 0, width, height)
        var sx = width / 16.0
        var sy = height / 16.0
        ctx.save()
        ctx.scale(sx, sy)
        ctx.globalAlpha = iconOpacity
        ctx.fillStyle = fg
        ctx.beginPath()
        ctx.moveTo(3.2, 1.5)
        ctx.lineTo(12.8, 1.5)
        ctx.quadraticCurveTo(14.3, 1.5, 14.3, 3.0)
        ctx.lineTo(14.3, 8.6)
        ctx.quadraticCurveTo(14.3, 12.2, 8.0, 15.0)
        ctx.quadraticCurveTo(1.7, 12.2, 1.7, 8.6)
        ctx.lineTo(1.7, 3.0)
        ctx.quadraticCurveTo(1.7, 1.5, 3.2, 1.5)
        ctx.closePath()
        ctx.fill()
        ctx.globalCompositeOperation = "destination-out"
        ctx.fillStyle = "#000000"
        ctx.fillRect(4.4, 4.3, 7.2, 2.2)
        ctx.fillRect(6.9, 6.2, 2.2, 5.7)
        ctx.restore()
      }
    }
    onPressed: function(b) {
      if (b === Qt.MiddleButton) root.refresh()
      else if (b === Qt.RightButton) root.openExpanded("overview")
      else root.togglePanel()
    }
  }


}
