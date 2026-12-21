defmodule A2.MixProject do
  use Mix.Project
  def project, do: [app: :a2, version: "1.0.0", deps: deps()]
  defp deps, do: [{:waybill_fixture_shared, "~> 1.2"}]
end
