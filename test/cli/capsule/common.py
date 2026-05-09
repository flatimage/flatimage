#!/bin/python3

from cli.test_base import TestBase

class CapsuleTestBase(TestBase):
  """
  Base class for capsule tests providing shared utilities
  """

  def setUp(self):
    super().setUp()

  def tearDown(self):
    super().tearDown()
