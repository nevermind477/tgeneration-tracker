import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Compact popover for the v2 daemon state.
Item {
  id: root
  visible: false

  property QtObject bar: null
  property var anchorItem: null
  property var hostWidget: null
  property var service: null
  property var expandedWindow: null

  property bool _open: false
  readonly property bool opened: _open
  readonly property color fg: Color.popups.text
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Color.accent
  readonly property color urgent: Color.urgent

  function open() { _open = true }
  function close() { _open = false }
  function toggle() { if (_open) close(); else open() }
  function openExpanded(tabName) {
    close()
    if (expandedWindow) expandedWindow.showTab(tabName || "overview")
  }

  KeyboardPanel {
    id: card
    anchorItem: root.anchorItem
    bar: root.bar
    owner: root.hostWidget || root
    open: root._open
    padding: Style.spacing.popupPadding
    contentWidth: fittedContentWidth(Style.space(390))
    contentHeight: fittedContentHeight(contentCol.implicitHeight, Style.space(640))
    focusTarget: panelKeys

    Item {
      id: panelKeys
      anchors.fill: parent
      Keys.onEscapePressed: root.close()
    }

    Column {
      id: contentCol
      width: parent.width
      spacing: Style.space(10)

      Row {
        width: parent.width
        spacing: Style.space(8)

        Rectangle {
          width: Style.space(26)
          height: width
          radius: width / 2
          color: Color.accent
          Text {
            anchors.centerIn: parent
            text: "T"
            color: Color.background
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            font.bold: true
          }
        }

        Column {
          width: parent.width - parent.spacing - Style.space(26) - statusChip.width
          spacing: Style.space(1)
          Text {
            text: "T-GENERATION TRACKER"
            color: root.accent
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
          }
          Text {
            width: parent.width
            elide: Text.ElideRight
            text: root.service && root.service.studentName !== ""
              ? root.service.studentName : "Профиль не выбран"
            color: root.fg
            font.family: Style.font.family
            font.pixelSize: Style.font.body
            font.bold: true
          }
        }

        Rectangle {
          id: statusChip
          implicitWidth: statusText.implicitWidth + Style.space(12)
          implicitHeight: Style.space(22)
          radius: height / 2
          color: Util.alpha(Color.foreground, 0.08)
          border.width: 1
          border.color: root.service && root.service.error !== "" ? root.urgent : Color.muted
          Text {
            id: statusText
            anchors.centerIn: parent
            text: root.service
              ? (root.service.error !== "" ? "offline" : (root.service.lastUpdated || "--:--"))
              : "--:--"
            color: root.service && root.service.error !== "" ? root.urgent : root.dimFg
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
          }
        }
      }

      Rectangle {
        width: parent.width
        height: 1
        color: Color.muted
        opacity: 0.35
      }

      Row {
        width: parent.width
        spacing: Style.space(8)

        Kpi {
          width: (contentCol.width - Style.space(16)) / 3
          height: Style.space(62)
          label: "МЕСТО"
          value: root.service && root.service.personal.place
            ? "#" + root.service.personal.place : "#—"
        }
        Kpi {
          width: (contentCol.width - Style.space(16)) / 3
          height: Style.space(62)
          label: "БАЛЛЫ"
          value: root.service && root.service.personal.score !== undefined
            ? String(root.service.personal.score) : "—"
        }
        Kpi {
          width: (contentCol.width - Style.space(16)) / 3
          height: Style.space(62)
          label: "ВИНСТРИК"
          value: root.service && root.service.streak.current !== undefined
            ? root.service.streak.current + " дн." : "0 дн."
          valueColor: root.accent
        }
      }

      Text {
        text: "АКТИВНОСТЬ • ПОСЛЕДНИЕ 3 МЕСЯЦА"
        color: root.dimFg
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
      }
      Heatmap {
        weeks: root.service ? root.service.heatmapWeeks : []
        maxWeeks: 14
        cellSize: 11
        gap: 3
        showHover: false
      }

      Text {
        text: "БЛИЖАЙШИЕ ДЕДЛАЙНЫ"
        color: root.dimFg
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
      }

      Column {
        width: parent.width
        spacing: Style.space(4)
        Repeater {
          model: root.service ? root.service.deadlines.slice(0, 1) : []
          Rectangle {
            required property var modelData
            width: parent.width
            height: Style.space(48)
            radius: Style.cornerRadius
            color: Util.alpha(Color.foreground, 0.08)
            border.width: 1
            border.color: root.service && root.service.isDeadlineUrgent(modelData)
              ? root.urgent : Color.muted
            Column {
              anchors.left: parent.left
              anchors.leftMargin: Style.space(8)
              anchors.verticalCenter: parent.verticalCenter
              width: parent.width - dueText.width - Style.space(20)
              spacing: Style.space(2)
              Text {
                width: parent.width
                elide: Text.ElideRight
                text: modelData.title
                color: root.fg
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
              }
              Text {
                text: (modelData.total > 0
                  ? (modelData.solved + "/" + modelData.total + " задач")
                  : "задачи не синхронизированы")
                  + " • " + root.service.countdown(modelData.due_at)
                color: root.service.isDeadlineUrgent(modelData) ? root.urgent : root.dimFg
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
              }
            }
            Text {
              id: dueText
              anchors.right: parent.right
              anchors.rightMargin: Style.space(8)
              anchors.top: parent.top
              anchors.topMargin: Style.space(8)
              text: root.service.formatDeadline(modelData.due_at)
              color: root.service.isDeadlineUrgent(modelData) ? root.urgent : root.dimFg
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
            }
            MouseArea {
              anchors.fill: parent
              cursorShape: Qt.PointingHandCursor
              onClicked: Qt.openUrlExternally(root.service.algocoursesUrl(modelData.contest_ids))
            }
          }
        }
        Text {
          visible: !root.service || root.service.deadlines.length === 0
          text: "нет данных — выполни `tgen sync`"
          color: root.dimFg
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
        }
      }

      Text {
        text: "ПОСЛЕДНИЕ ПОСЫЛКИ"
        color: root.dimFg
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
      }

      Column {
        width: parent.width
        spacing: Style.space(4)
        Repeater {
          model: root.service ? root.service.recentRuns.slice(0, 1) : []
          Rectangle {
            required property var modelData
            width: parent.width
            height: Style.space(30)
            radius: Style.cornerRadius
            color: Util.alpha(Color.foreground, 0.08)
            Text {
              anchors.left: parent.left
              anchors.leftMargin: Style.space(8)
              anchors.verticalCenter: parent.verticalCenter
              text: "run " + modelData.run_id + " • prob " + modelData.prob_id
              color: root.fg
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
            }
            Text {
              anchors.right: parent.right
              anchors.rightMargin: Style.space(8)
              anchors.verticalCenter: parent.verticalCenter
              text: modelData.verdict + (modelData.score !== null ? " • " + modelData.score : "")
              color: root.service.verdictColor(modelData.verdict)
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              font.bold: true
            }
          }
        }
        Text {
          visible: !root.service || root.service.recentRuns.length === 0
          text: "нет посылок — выполни `tgen sync`"
          color: root.dimFg
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
        }
      }

      Row {
        width: parent.width
        spacing: Style.space(8)
        ActionButton {
          label: "Обновить"
          onClicked: root.service.refresh()
        }
        ActionButton {
          label: "Аналитика"
          onClicked: root.openExpanded("overview")
        }
        Item { width: Math.max(0, contentCol.width - Style.space(200)); height: 1 }
        Text {
          anchors.verticalCenter: parent.verticalCenter
          text: root.service && root.service.authenticated
            ? "auth: " + root.service.authMethod : "auth: anonymous"
          color: root.dimFg
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
        }
      }
    }
  }
}
