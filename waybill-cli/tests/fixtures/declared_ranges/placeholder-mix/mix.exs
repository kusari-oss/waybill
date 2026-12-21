defmodule App.MixProject do
  use Mix.Project
  def project, do: [app: :app, version: "1.0.0", deps: deps()]
  defp deps do
    [{:waybill_fixture_path, path: "../waybill_fixture_path"}, {:waybill_fixture_git, github: "example/waybill_fixture_git"}]
  end
end
