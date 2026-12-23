# Data model: spec 1996

- **`read_chart_at(chart_dir, named, depth, origin, unnamed, lost, images)`**: `named` is where this chart's files are named; `images` collects subchart image references.
- **Subchart kinds:** packaged (`charts/<file>.tgz`, dependencies tagged `ChartsTarball`) and directory (`charts/<name>/`, dependencies `ChartYaml`).
- **`HelmLoss::UnreadableEntry`** (spec 1994): gains unreadable templates and directory subcharts.
