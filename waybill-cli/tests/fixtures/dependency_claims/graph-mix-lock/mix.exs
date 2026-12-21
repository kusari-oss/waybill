defmodule App.MixProject do
  use Mix.Project
  def project, do: [app: :waybill_fixture_app, version: "1.0.0", deps: [{:waybill_fixture_dep, "1.0.0"}]]
end
