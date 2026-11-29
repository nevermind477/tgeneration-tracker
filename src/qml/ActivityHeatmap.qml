import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "components"

// Full Activity Heatmap & Win Streak view: period switching (3m/6m/1y/all),
// stats header above calendar, GitHub-style heatmap grid, streak analytics,
// and click-to-inspect day details.
Flickable {
  id: root

  property var service: null
  property var selectedDay: null
  property string initialDate: ""

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent

  readonly property var hm: root.service && root.service.heatmap ? root.service.heatmap : ({})
  readonly property var stats: hm.stats || ({})
  readonly property var st: root.service && root.service.streak ? root.service.streak : ({})

  function selectDateByString(dateStr) {
    if (!dateStr || !hm || !Array.isArray(hm.weeks)) return
    for (var w = 0; w < hm.weeks.length; w++) {
      var days = hm.weeks[w].days || []
      for (var d = 0; d < days.length; d++) {
        if (days[d].date === dateStr) {
          selectedDay = days[d]
          return
        }
      }
    }
  }

  onInitialDateChanged: {
    if (initialDate !== "") selectDateByString(initialDate)
  }

  contentHeight: col.implicitHeight + Style.space(14)
  clip: true
  boundsBehavior: Flickable.StopAtBounds

  Column {
    id: col
    width: root.width
    spacing: Style.space(12)

    // Win Streak summary row
    Row {
      width: parent.width
      spacing: Style.space(10)

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "ТЕКУЩИЙ ВИНСТРИК"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: (root.st.current_streak || 0) + " дн."
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: (root.st.current_streak || 0) > 0 ? root.accent : root.fg
        }
        Text {
          text: root.st.at_risk ? "Решите задачу сегодня!" : (root.st.solved_today ? "Сегодня засчитано ✓" : "Серия не активна")
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "МАКС. ВИНСТРИК"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: (root.st.max_streak || 0) + " дн."
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.fg
        }
        Text {
          text: "Средняя серия: " + (root.st.avg_streak || 0) + " дн."
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "АКТИВНЫХ ДНЕЙ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: String(root.stats.active_days || 0)
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.fg
        }
        Text {
          text: "Среднее: " + (root.stats.avg_per_active_day || 0) + " зад./день"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "РЕКОРДНЫЙ ДЕНЬ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: (root.stats.max_tasks_per_day || 0) + " задач"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.accent
        }
        Text {
          text: root.stats.most_productive_day ? String(root.stats.most_productive_day) : "Пока не зафиксирован"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }
    }

    // Stats above calendar + Period switcher
    StatCard {
      width: parent.width

      Row {
        width: parent.width
        spacing: Style.space(8)

        Column {
          width: parent.width - periodRow.width - Style.space(8)
          spacing: Style.space(4)

          Text {
            text: "КАЛЕНДАРЬ АКТИВНОСТИ"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            font.bold: true
            color: root.dimFg
          }

          Text {
            width: parent.width
            wrapMode: Text.WordWrap
            text: "Всего решено: " + (root.stats.total_solved_all_time || 0)
              + "  •  Отслежено с " + (root.st.history_start_date || "—") + ": " + (root.stats.tracked_solved || 0)
              + "  •  За 7 дн.: " + (root.stats.last_7_days || 0)
              + "  •  За 30 дн.: " + (root.stats.last_30_days || 0)
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            color: root.fg
          }
        }

        Row {
          id: periodRow
          spacing: Style.space(4)
          anchors.verticalCenter: parent.verticalCenter

          Repeater {
            model: [
              { id: "3m", label: "3 мес." },
              { id: "6m", label: "6 мес." },
              { id: "1y", label: "1 год" },
              { id: "all", label: "Всё время" }
            ]
            Button {
              required property var modelData
              text: modelData.label
              selected: root.service && root.service.activePeriod === modelData.id
              bordered: true
              fontSize: Style.font.caption
              horizontalPadding: Style.space(7)
              foreground: root.fg
              accent: root.accent
              onClicked: if (root.service) root.service.setHeatmapPeriod(modelData.id)
            }
          }
        }
      }

      HeatmapGrid {
        width: parent.width
        compact: false
        heatmapData: root.hm
        selectedDate: root.selectedDay ? String(root.selectedDay.date || "") : ""
        onDayClicked: function(dayObj) { root.selectedDay = dayObj }
      }

      Text {
        width: parent.width
        wrapMode: Text.WordWrap
        text: String(root.st.history_note || "")
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        color: root.dimFg
      }
    }

    // Selected day details
    StatCard {
      width: parent.width
      visible: root.selectedDay !== null

      Text {
        text: root.selectedDay ? ("АКТИВНОСТЬ ЗА " + root.selectedDay.date) : ""
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.accent
      }

      Text {
        visible: root.selectedDay && Number(root.selectedDay.count || 0) === 0
        text: "В этот календарный день не зафиксировано решённых задач."
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.dimFg
      }

      Text {
        visible: root.selectedDay && Number(root.selectedDay.count || 0) > 0
        text: root.selectedDay
          ? ("Решено задач: " + root.selectedDay.count + "  •  Отправок/улучшений: " + root.selectedDay.events_count + "  •  Получено баллов: +" + root.selectedDay.points)
          : ""
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.fg
      }

      Column {
        width: parent.width
        spacing: Style.space(4)
        visible: root.selectedDay && Array.isArray(root.selectedDay.tasks) && root.selectedDay.tasks.length > 0

        Repeater {
          model: root.selectedDay && Array.isArray(root.selectedDay.tasks) ? root.selectedDay.tasks : []
          Text {
            required property var modelData
            width: parent.width
            elide: Text.ElideRight
            text: "• [" + modelData.contest_name + "] " + modelData.title + " (" + modelData.score + " б.)"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            color: root.fg
          }
        }
      }
    }

    // Recent active days log
    StatCard {
      width: parent.width
      Text {
        text: "ИСТОРИЯ РЕШЕНИЙ ПО ДНЯМ"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }

      Text {
        visible: !root.st.daily_history || root.st.daily_history.length === 0
        text: "История по дням начнёт заполняться по мере появления новых решённых задач после установки плагина."
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        width: parent.width
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.dimFg
      }

      Column {
        width: parent.width
        spacing: Style.space(6)
        Repeater {
          model: (root.st && Array.isArray(root.st.daily_history)) ? root.st.daily_history.slice(0, 14) : []
          Row {
            required property var modelData
            width: parent.width
            spacing: Style.space(8)
            Text {
              width: Style.space(95)
              text: modelData.date
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
              font.bold: true
              color: root.accent
            }
            Text {
              width: parent.width - Style.space(105)
              elide: Text.ElideRight
              text: "Решено: " + modelData.solved_count + " (+" + modelData.points_gained + " б.)"
              textFormat: Text.PlainText
              font.family: Style.font.family
              font.pixelSize: Style.font.bodySmall
              color: root.fg
            }
          }
        }
      }
    }
  }
}
