defmodule A1.MixProject do
  use Mix.Project
  def project, do: [app: :a1, version: "1.0.0", deps: deps()]
  defp deps, do: [{:waybill_fixture_shared, "~> 1.1"}]
end
