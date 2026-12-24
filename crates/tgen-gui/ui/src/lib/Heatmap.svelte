<script>
  import { buildHeatmap } from "./api.js";

  const monthNames = [
    "янв", "фев", "мар", "апр", "май", "июн",
    "июл", "авг", "сен", "окт", "ноя", "дек",
  ];

  let { activity = [], days = 182, cellSize = 14, onSelect = () => {} } = $props();
  const columns = $derived(buildHeatmap(activity, days));
  const labels = $derived(buildMonthLabels(columns));
  let viewport = $state(null);

  function buildMonthLabels(weeks) {
    let lastMonth = -1;
    return weeks.map((week) => {
      const first = week[0];
      if (!first) return "";
      const date = new Date(`${first.date}T00:00:00`);
      if (Number.isNaN(date.getTime())) return "";
      const month = date.getMonth();
      if (month === lastMonth) return "";
      lastMonth = month;
      return monthNames[month];
    });
  }

  $effect(() => {
    if (viewport && Array.isArray(activity) && days > 0) {
      requestAnimationFrame(() => {
        viewport.scrollLeft = viewport.scrollWidth;
      });
    }
  });
</script>

<div class="heatmap-scroll" bind:this={viewport}>
  <div class="heatmap-months">
    {#each columns as week, index}
      <div class="month" style={`width:${cellSize}px`}>{labels[index]}</div>
    {/each}
  </div>
  <div class="heatmap">
    {#each columns as week}
      <div class="col">
        {#each week as cell}
          <div
            class="cell l{cell.level}"
            class:today={cell.today}
            style={`width:${cellSize}px;height:${cellSize}px`}
            title={`${cell.date}: решено ${cell.count}`}
            role="button"
            tabindex="0"
            onclick={() => onSelect(cell.date)}
            onkeydown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                onSelect(cell.date);
              }
            }}
          ></div>
        {/each}
      </div>
    {/each}
  </div>
</div>
<div class="legend">
  <span>меньше</span>
  <i class="l0"></i><i class="l1"></i><i class="l2"></i><i class="l3"></i><i class="l4"></i>
  <span>больше</span>
</div>
