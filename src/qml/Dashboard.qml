import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "components"

// Overview & Progress Dynamics tab inside ExpandedWindow.
Flickable {
  id: root

  property var service: null
  signal openTabRequested(string tabName)

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent

  contentHeight: col.implicitHeight + Style.space(12)
  clip: true
  boundsBehavior: Flickable.StopAtBounds

  Column {
    id: col
    width: root.width
    spacing: Style.space(12)

    readonly property var p: root.service ? root.service.personal : ({})
    readonly property var st: root.service ? root.service.streak : ({})
    readonly property var dyn: root.service ? root.service.dynamics : ({})

    // Top 4 KPI cards
    Row {
      width: parent.width
      spacing: Style.space(10)

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "МЕСТО В ПАРАЛЛЕЛИ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: col.p.place ? ("#" + col.p.place + " / " + col.p.total_participants) : "#—"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.fg
        }
        Text {
          text: "Выше: " + (col.p.participants_above !== undefined ? col.p.participants_above : 0)
            + " • Ниже: " + (col.p.participants_below !== undefined ? col.p.participants_below : 0)
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "БАЛЛЫ РЕЙТИНГА"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: col.p.official_score !== undefined ? String(col.p.official_score) : "0"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.accent
        }
        Text {
          text: col.p.participants_tied > 0 ? ("Ничья ещё с " + col.p.participants_tied) : "Уникальный балл"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "🔥 ВИНСТРИК"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: (col.st.current_streak !== undefined ? col.st.current_streak : 0) + " дн."
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: (col.st.current_streak || 0) > 0 ? root.accent : root.fg
        }
        Text {
          text: "Рекорд: " + (col.st.max_streak || 0) + " дн. • Активных: " + (col.st.active_days || 0)
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      StatCard {
        width: (parent.width - Style.space(30)) / 4
        Text {
          text: "РЕШЕНО ЗАДАЧ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          text: (col.p.total_solved !== undefined ? col.p.total_solved : 0) + " / " + (col.p.total_problems || 0)
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.heading
          font.bold: true
          color: root.fg
        }
        Text {
          text: (col.p.in_contest_solved || 0) + " в туре • " + (col.p.upsolving_solved || 0) + " дорешка"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }
    }

    // Nearest neighbors in rating
    Row {
      width: parent.width
      spacing: Style.space(10)

      StatCard {
        width: (parent.width - Style.space(10)) / 2
        Text {
          text: "ОТСТАВАНИЕ ОТ БЛИЖАЙШЕГО СВЕРХУ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          width: parent.width
          elide: Text.ElideRight
          text: col.p.gap_to_above !== null && col.p.gap_to_above !== undefined
            ? ("−" + col.p.gap_to_above + " б. от " + col.p.above_name + " (" + col.p.above_score + " б.)")
            : "Вы на 1 месте!"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          color: root.fg
        }
      }

      StatCard {
        width: (parent.width - Style.space(10)) / 2
        Text {
          text: "ПРЕИМУЩЕСТВО НАД БЛИЖАЙШИМ СНИЗУ"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          width: parent.width
          elide: Text.ElideRight
          text: col.p.lead_over_below !== null && col.p.lead_over_below !== undefined
            ? ("+" + col.p.lead_over_below + " б. над " + col.p.below_name + " (" + col.p.below_score + " б.)")
            : "Ниже никого нет"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.body
          color: root.fg
        }
      }
    }

    // Contest breakdown
    StatCard {
      width: parent.width
      Text {
        text: "РЕЗУЛЬТАТЫ ПО КОНТЕСТАМ"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }

      Flow {
        width: parent.width
        spacing: Style.space(6)
        Repeater {
          model: col.p.contest_scores || []
          BorderSurface {
            required property var modelData
            width: Math.max(Style.space(170), contestText.implicitWidth + Style.space(18))
            height: Style.space(42)
            radius: Style.cornerRadius
            color: Style.normalFillFor(root.fg, root.accent)
            borderSpec: Border.controlSpec("normal", root.fg, root.accent)

            Column {
              id: contestText
              anchors.centerIn: parent
              width: parent.width - Style.space(14)
              Text {
                width: parent.width
                elide: Text.ElideRight
                text: modelData.name
                textFormat: Text.PlainText
                font.family: Style.font.family
                font.pixelSize: Style.font.caption
                color: root.dimFg
              }
              Text {
                text: modelData.has_data ? ("Баллы в туре: " + modelData.score) : "Нет данных (не открыт)"
                textFormat: Text.PlainText
                font.family: Style.font.family
                font.pixelSize: Style.font.bodySmall
                font.bold: true
                color: modelData.has_data ? root.fg : root.dimFg
              }
            }
          }
        }
      }
    }

    // Progress dynamics section
    StatCard {
      width: parent.width

      Row {
        width: parent.width
        spacing: Style.space(8)
        Text {
          width: parent.width - histBadge.width - Style.space(8)
          text: "ДИНАМИКА ПРОГРЕССА"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          font.bold: true
          color: root.dimFg
        }
        Text {
          id: histBadge
          text: col.dyn.snapshot_count ? ("Снимков: " + col.dyn.snapshot_count) : ""
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.dimFg
        }
      }

      Row {
        width: parent.width
        spacing: Style.space(12)

        Text {
          readonly property int sd: Number(col.dyn.score_delta || 0)
          text: "Баллы за всё время наблюдений: " + (sd >= 0 ? "+" : "") + sd
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.fg
        }
        Text {
          readonly property int rd: Number(col.dyn.rank_delta || 0)
          text: "Изменение места: " + (rd > 0 ? ("▲ +" + rd) : (rd < 0 ? ("▼ " + rd) : "0"))
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: rd > 0 ? root.accent : root.fg
        }
        Text {
          text: "За неделю: " + (col.dyn.week_score_delta !== null && col.dyn.week_score_delta !== undefined
            ? ((col.dyn.week_score_delta >= 0 ? "+" : "") + col.dyn.week_score_delta + " б.") : "нет данных")
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.dimFg
        }
        Text {
          text: "За месяц: " + (col.dyn.month_score_delta !== null && col.dyn.month_score_delta !== undefined
            ? ((col.dyn.month_score_delta >= 0 ? "+" : "") + col.dyn.month_score_delta + " б.") : "нет данных")
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.dimFg
        }
      }

      Text {
        visible: !col.dyn.has_enough_history && String(col.dyn.message || "") !== ""
        width: parent.width
        wrapMode: Text.WordWrap
        text: String(col.dyn.message || "")
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.accent
      }

      Row {
        width: parent.width
        spacing: Style.space(10)

        LineChart {
          width: (parent.width - Style.space(20)) / 3
          title: "Баллы по времени"
          series: col.dyn.points_series || []
          emptyText: "Появится после 2+ дней снимков"
        }
        LineChart {
          width: (parent.width - Style.space(20)) / 3
          title: "Место в рейтинге (выше — лучше)"
          series: col.dyn.rank_series || []
          invertY: true
          emptyText: "Появится после 2+ дней снимков"
        }
        LineChart {
          width: (parent.width - Style.space(20)) / 3
          title: "Решено задач по дням"
          series: col.dyn.daily_solved_series || []
          barMode: true
          emptyText: "Пока нет отслеживаемых решений по дням"
        }
      }
    }
  }
}
