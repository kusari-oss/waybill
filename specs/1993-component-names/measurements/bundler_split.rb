# Spec 1993 (plan time): print what Bundler parses from each lockfile.
# Run from a directory holding a Gemfile, with BUNDLE_GEMFILE set to it.

require 'bundler'
ARGV.each do |f|
  p = Bundler::LockfileParser.new(File.read(f))
  puts "== #{File.basename(f)}  platforms=#{p.platforms.map(&:to_s).inspect}"
  p.specs.each { |s| puts "  #{s.name}  version=#{s.version}  platform=#{s.platform}  deps=#{s.dependencies.map { |d| "#{d.name} #{d.requirement}" }.inspect}" }
end
