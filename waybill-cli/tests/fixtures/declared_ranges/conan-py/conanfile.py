from conan import ConanFile


class App(ConanFile):
    name = "waybill-fixture-app"
    version = "1.0.0"
    requires = ["waybill-fixture-a/1.0.0", "waybill-fixture-r/[>=1.0 <2]"]
    test_requires = ["waybill-fixture-t/2.0.0"]
