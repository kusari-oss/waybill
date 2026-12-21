defmodule WaybillFixtureApp.MixProject do
  use Mix.Project
  def project, do: [app: :waybill_fixture_app, version: "1.0.0", deps: deps()]
  defp deps do
    [
      {:waybill_fixture_lib, "~> 1.2"},
      {:waybill_fixture_other, ">= 2.0.0 and < 3.0.0"},
      {:waybill_fixture_exact, "1.4.0"},
      {:waybill_fixture_eq, "== 1.4.0"}
    ]
  end
end
