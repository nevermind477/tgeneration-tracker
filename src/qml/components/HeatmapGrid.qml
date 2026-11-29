import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// GitHub-style Activity Heatmap with theme-adaptive 5-level intensity palette,
// compact mode (for the bar popup) and full mode (with month labels, weekday labels,
// legend, hover tooltip, and day click inspection).
Item {
  id: root

  property var heatmapData: ({})
  property bool compact: false
  property string selectedDate: ""

  signal dayClicked(var dayObj)
  signal openFullRequested(string dateStr)

  readonly property var weeks: (heatmapData && Array.isArray(heatmapData.weeks)) ? heatmapData.weeks : []
  readonly property var monthLabels: (heatmapData && Array.isArray(heatmapData.month_labels)) ? heatmapData.month_labels : []
  readonly property var weekdayLabels: (heatmapData && Array.isArray(heatmapData.weekday_labels)) ? heatmapData.weekday_labels : ["Пн","Вт","Ср","Чт","Пт","Сб","Вс"]
  readonly property var legendRanges: (heatmapData && Array.isArray(heatmapData.legend_ranges)) ? heatmapData.legend_ranges : []

  readonly property int cellSize: compact ? Style.space(11) : Style.space(13)
  readonly property int cellGap: compact ? Style.space(3) : Style.space(3)
  readonly property int labelColWidth: compact ? 0 : Style.space(24)

  // Compact mode shows the latest 14 weeks (or fewer if unavailable) in a clean grid
  readonly property var visibleWeeks: {
    if (!compact) return weeks
    if (weeks.length <= 14) return weeks
    return weeks.slice(weeks.length - 14)
  }

  readonly property color fg: Commons.Color.popups.text
  readonly property color bg: Commons.Color.popups.background
  readonly property color accent: Commons.Color.accent

  function levelColor(level, inRange) {
    if (!inRange) return Qt.rgba(fg.r, fg.g, fg.b, 0.03)
    if (level <= 0) return Qt.rgba(fg.r, fg.g, fg.b, 0.08)
    if (level === 1) return Qt.rgba(accent.r, accent.g, accent.b, 0.28)
    if (level === 2) return Qt.rgba(accent.r, accent.g, accent.b, 0.50)
    if (level === 3) return Qt.rgba(accent.r, accent.g, accent.b, 0.74)
    return accent
  }

  function scrollToEnd() {
    if (flick.contentWidth > flick.width) {
      flick.contentX = flick.contentWidth - flick.width
    }
  }

  onWeeksChanged: Qt.callLater(scrollToEnd)
  onWidthChanged: Qt.callLater(scrollToEnd)

  property var hoveredDay: null

  implicitWidth: compact
    ? Math.min(Style.space(320), visibleWeeks.length * (cellSize + cellGap))
    : Style.space(760)
  implicitHeight: mainCol.implicitHeight

  Column {
    id: mainCol
    anchors.fill: parent
    spacing: Style.space(6)

    Row {
      width: parent.width
      spacing: Style.space(6)

      // Weekday labels column (full mode only)
      Column {
        visible: !root.compact
        width: root.labelColWidth
        spacing: root.cellGap
        topPadding: Style.space(18)

        Repeater {
          model: root.weekdayLabels
          Item {
            required property int index
            required property string modelData
            width: root.labelColWidth
            height: root.cellSize
            Text {
              anchors.verticalCenter: parent.verticalCenter
              anchors.right: parent.right
              anchors.rightMargin: Style.space(2)
              visible: index === 0 || index === 2 || index === 4 || index === 6
              text: modelData
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.caption
              color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.55)
            }
          }
        }
      }

      // Scrollable week columns (auto-scrolls to current date)
      Flickable {
        id: flick
        width: parent.width - (root.compact ? 0 : root.labelColWidth + Style.space(6))
        height: gridCol.implicitHeight
        contentWidth: gridCol.implicitWidth
        contentHeight: gridCol.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentWidth > width

        Column {
          id: gridCol
          spacing: Style.space(4)

          // Month labels row (full mode only)
          Row {
            visible: !root.compact
            spacing: root.cellGap
            height: visible ? Style.space(14) : 0
            Repeater {
              model: root.visibleWeeks.length
              Item {
                required property int index
                width: root.cellSize
                height: Style.space(14)
                Text {
                  readonly property string lbl: (index < root.monthLabels.length && root.monthLabels[index])
                    ? String(root.monthLabels[index].label || "") : ""
                  text: lbl
                  textFormat: Text.PlainText
                  font.family: Style.font.family
                  font.pixelSize: Style.font.caption
                  color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.65)
                }
              }
            }
          }

          // Week columns x 7 day squares
          Row {
            spacing: root.cellGap
            Repeater {
              model: root.visibleWeeks
              Column {
                required property var modelData
                spacing: root.cellGap
                Repeater {
                  model: modelData.days || []
                  Rectangle {
                    id: dayCell
                    required property var modelData
                    readonly property var dayObj: modelData
                    readonly property bool isSelected: root.selectedDate !== "" && dayObj.date === root.selectedDate
                    width: root.cellSize
                    height: root.cellSize
                    radius: Math.max(2, Math.min(3, Style.cornerRadius > 0 ? Style.cornerRadius : 2))
                    color: root.levelColor(Number(dayObj.level || 0), dayObj.in_range !== false)
                    border.width: (isSelected || dayObj.is_today) ? 1 : 0
                    border.color: isSelected
                      ? root.fg
                      : (dayObj.is_today ? Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.6) : "transparent")
                    opacity: dayObj.is_future ? 0.25 : 1.0

                    MouseArea {
                      anchors.fill: parent
                      hoverEnabled: true
                      cursorShape: Qt.PointingHandCursor
                      onEntered: root.hoveredDay = dayCell.dayObj
                      onExited: {
                        if (root.hoveredDay && root.hoveredDay.date === dayCell.dayObj.date)
                          root.hoveredDay = null
                      }
                      onClicked: {
                        root.dayClicked(dayCell.dayObj)
                        if (root.compact) root.openFullRequested(dayCell.dayObj.date)
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }

    // Inline tooltip / legend bar
    Row {
      width: parent.width
      spacing: Style.space(8)

      Text {
        width: parent.width - legendRow.width - Style.space(8)
        elide: Text.ElideRight
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.72)
        text: {
          if (root.hoveredDay) {
            var d = root.hoveredDay
            var cnt = Number(d.count || 0)
            var pts = Number(d.points || 0)
            if (cnt === 0) return d.date + " • Нет активности"
            return d.date + " • Решено: " + cnt + " (+ " + pts + " б.)"
          }
          return root.compact ? "Нажмите на день для деталей" : "Наведите на день или нажмите для подробностей"
        }
      }

      Row {
        id: legendRow
        spacing: Style.space(4)
        anchors.verticalCenter: parent.verticalCenter

        Text {
          text: "Меньше"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.55)
          anchors.verticalCenter: parent.verticalCenter
        }

        Repeater {
          model: 5
          Rectangle {
            required property int index
            width: Style.space(9)
            height: Style.space(9)
            radius: 2
            color: root.levelColor(index, true)
            anchors.verticalCenter: parent.verticalCenter
          }
        }

        Text {
          text: "Больше"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.55)
          anchors.verticalCenter: parent.verticalCenter
        }
      }
    }
  }
}
